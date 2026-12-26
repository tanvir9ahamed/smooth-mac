//! Recording a screen, with what is heard, into a video file.
//!
//! Media Foundation is missing in some editions of Windows, so nothing here is linked: it is looked for when the
//! first recording starts.
use crate::Post;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TimeSpan;
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    pub monitor: isize,
    pub file: PathBuf,
    pub fps: u32,
    /// What the speakers play.
    pub sound: bool,
    pub microphone: bool,
    /// Largest picture an encoder is asked for.
    pub most: (u32, u32),
}
/// What encoders for H.264 take, in graphics cards as in Windows.
pub const MOST: (u32, u32) = (4096, 2304);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Pause(bool),
    Save,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The first picture is taken.
    Started,
    Saved(PathBuf),
    Failed(String),
}

static BUSY: AtomicUsize = AtomicUsize::new(0);
/// Wait until everything is written, once the recordings were told to end.
pub fn settle(most: Duration) {
    let since = Instant::now();
    while BUSY.load(SeqCst) > 0 && since.elapsed() < most {
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// Start. It ends with `Cmd::Save`, or when the sender is dropped, and the video is kept either way.
pub fn start(w: Wish, post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    BUSY.fetch_add(1, SeqCst);
    crate::util::thread("record", move || {
        // Whatever was open to ask for this has to close first.
        std::thread::sleep(Duration::from_millis(400));
        let file = w.file.clone();
        let done = Tape::new(&w).and_then(|mut t| {
            post(Event::Started);
            let tick = Duration::from_nanos(1_000_000_000 / w.fps.clamp(5, 60) as u64);
            let mut next = Instant::now();
            let run = loop {
                match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                    Ok(Cmd::Pause(on)) => t.pause(on),
                    Ok(Cmd::Save) | Err(RecvTimeoutError::Disconnected) => break Ok(()),
                    Err(RecvTimeoutError::Timeout) => {
                        // After a stall it goes on from now instead of catching up.
                        next = (next + tick).max(Instant::now());
                        if let Err(e) = t.step() {
                            break Err(e);
                        }
                    }
                }
            };
            // What there is until then is worth keeping also when something broke.
            t.finish().or(run)
        });
        post(match done {
            Ok(()) => Event::Saved(file),
            Err(e) => {
                let _ = std::fs::remove_file(&file);
                Event::Failed(e.message())
            }
        });
        BUSY.fetch_sub(1, SeqCst);
    });
    tx
}

const RATE: u32 = 48_000;
const CHANNELS: usize = 2;
/// How far the sound is written behind the picture, so that what arrives late still finds its place.
const BEHIND: Duration = Duration::from_millis(200);
fn ticks(d: Duration) -> i64 {
    (d.as_nanos() / 100) as i64
}
fn frames(d: Duration) -> usize {
    (d.as_nanos() * RATE as u128 / 1_000_000_000) as usize
}

/// The largest picture of the same shape within `most`, in even numbers as the encoder wants them.
fn fit(w: u32, h: u32, most: (u32, u32)) -> (u32, u32) {
    let k = (most.0 as f32 / w as f32).min(most.1 as f32 / h as f32).min(1.0);
    let even = |v: u32| (((v as f32 * k).round() as u32) & !1).max(16);
    (even(w), even(h))
}

struct Mf {
    plat: HMODULE,
    write: HMODULE,
}
macro_rules! call {
    ($m:expr, $name:literal, ($($t:ty),*), ($($a:expr),*)) => {{
        let f = GetProcAddress($m, s!($name)).ok_or_else(Error::from_thread)?;
        std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn($($t),*) -> HRESULT>(f)($($a),*).ok()?
    }};
}
impl Mf {
    fn new() -> Result<Mf> {
        unsafe {
            let load = |n| LoadLibraryExW(n, None, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(|_| Error::new(E_FAIL, "This Windows has no Media Feature Pack"));
            let m = Mf { plat: load(w!("mfplat.dll"))?, write: load(w!("mfreadwrite.dll"))? };
            call!(m.plat, "MFStartup", (u32, u32), (MF_VERSION, 0));
            Ok(m)
        }
    }
    fn attributes(&self) -> Result<IMFAttributes> {
        unsafe {
            let mut a: Option<IMFAttributes> = None;
            call!(self.plat, "MFCreateAttributes", (*mut Option<IMFAttributes>, u32), (&mut a, 4));
            a.ok_or_else(|| E_FAIL.into())
        }
    }
    fn media(&self) -> Result<IMFMediaType> {
        unsafe {
            let mut a: Option<IMFMediaType> = None;
            call!(self.plat, "MFCreateMediaType", (*mut Option<IMFMediaType>), (&mut a));
            a.ok_or_else(|| E_FAIL.into())
        }
    }
    fn sample(&self, b: &IMFMediaBuffer, at: i64, long: i64) -> Result<IMFSample> {
        unsafe {
            let mut a: Option<IMFSample> = None;
            call!(self.plat, "MFCreateSample", (*mut Option<IMFSample>), (&mut a));
            let s = a.ok_or_else(|| Error::from(E_FAIL))?;
            s.AddBuffer(b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(long)?;
            Ok(s)
        }
    }
    fn memory(&self, bytes: &[u8]) -> Result<IMFMediaBuffer> {
        unsafe {
            let mut a: Option<IMFMediaBuffer> = None;
            call!(self.plat, "MFCreateMemoryBuffer", (u32, *mut Option<IMFMediaBuffer>), (bytes.len() as u32, &mut a));
            let b = a.ok_or_else(|| Error::from(E_FAIL))?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            b.Unlock()?;
            b.SetCurrentLength(bytes.len() as u32)?;
            Ok(b)
        }
    }
    fn picture(&self, t: &ID3D11Texture2D) -> Result<IMFMediaBuffer> {
        unsafe {
            let mut a: Option<IMFMediaBuffer> = None;
            type Raw = *mut core::ffi::c_void;
            call!(self.plat, "MFCreateDXGISurfaceBuffer", (*const GUID, Raw, u32, BOOL, *mut Option<IMFMediaBuffer>), (&ID3D11Texture2D::IID, t.as_raw(), 0, BOOL(0), &mut a));
            let b = a.ok_or_else(|| Error::from(E_FAIL))?;
            let n = b.cast::<IMF2DBuffer>()?.GetContiguousLength()?;
            b.SetCurrentLength(n)?;
            Ok(b)
        }
    }
    fn manager(&self, d: &ID3D11Device) -> Result<IMFDXGIDeviceManager> {
        unsafe {
            let (mut token, mut a) = (0u32, None::<IMFDXGIDeviceManager>);
            call!(self.plat, "MFCreateDXGIDeviceManager", (*mut u32, *mut Option<IMFDXGIDeviceManager>), (&mut token, &mut a));
            let m = a.ok_or_else(|| Error::from(E_FAIL))?;
            m.ResetDevice(d, token)?;
            Ok(m)
        }
    }
    fn writer(&self, file: &Path, a: &IMFAttributes) -> Result<IMFSinkWriter> {
        unsafe {
            let (name, mut w) = (HSTRING::from(file.as_os_str()), None::<IMFSinkWriter>);
            type Raw = *mut core::ffi::c_void;
            call!(self.write, "MFCreateSinkWriterFromURL", (PCWSTR, Raw, Raw, *mut Option<IMFSinkWriter>), (PCWSTR(name.as_ptr()), std::ptr::null_mut(), a.as_raw(), &mut w));
            w.ok_or_else(|| E_FAIL.into())
        }
    }
}

/// One source of sound.
struct Ear {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    /// Samples that are not in the file yet.
    heard: VecDeque<i16>,
}
impl Ear {
    fn new(microphone: bool) -> Result<Ear> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let d = all.GetDefaultAudioEndpoint(if microphone { eCapture } else { eRender }, eConsole)?;
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let align = CHANNELS as u16 * 2;
            let f = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: CHANNELS as u16,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * align as u32,
                nBlockAlign: align,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if microphone { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 10_000_000, 0, &f, None)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Ear { client, capture, heard: VecDeque::new() })
        }
    }
    /// Take what has come. `ahead` is how much of the time that has passed is not in the file yet, in frames.
    fn listen(&mut self, ahead: Option<usize>) -> Result<()> {
        unsafe {
            loop {
                let n = self.capture.GetNextPacketSize()?;
                if n == 0 {
                    break;
                }
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                if let Some(ahead) = ahead {
                    // Speakers that are silent say nothing at all, so there may be a hole before this.
                    let hole = ahead.saturating_sub(self.heard.len() / CHANNELS + n as usize);
                    if hole > RATE as usize / 20 {
                        self.heard.extend(std::iter::repeat_n(0, hole * CHANNELS));
                    }
                    let n = n as usize * CHANNELS;
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                        self.heard.extend(std::iter::repeat_n(0, n));
                    } else {
                        self.heard.extend(std::slice::from_raw_parts(p as *const i16, n));
                    }
                }
                self.capture.ReleaseBuffer(n)?;
            }
            if let Some(ahead) = ahead {
                // The clock of the sound card may run a little faster than ours.
                let much = (self.heard.len() / CHANNELS).saturating_sub(ahead + RATE as usize / 5);
                self.heard.drain(..much * CHANNELS);
            }
            Ok(())
        }
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// Take from every source and lay them over each other. Where one has nothing, it is silent.
fn mix(from: &mut [&mut VecDeque<i16>], frames: usize) -> Vec<i16> {
    let mut out = vec![0i16; frames * CHANNELS];
    for q in from {
        let n = q.len().min(out.len());
        for (o, s) in out.iter_mut().zip(q.drain(..n)) {
            *o = o.saturating_add(s);
        }
    }
    out
}

struct Tape {
    mf: Mf,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    writer: IMFSinkWriter,
    picture: u32,
    sound: Option<u32>,
    ears: Vec<Ear>,
    size: (u32, u32),
    /// The screen as it was last.
    seen: Option<ID3D11Texture2D>,
    long: i64,
    /// Time in the video: up to the last pause, and since when it goes on.
    past: Duration,
    since: Option<Instant>,
    /// The last picture, and how many frames of sound are in the file.
    last: i64,
    written: usize,
}
impl Tape {
    fn new(w: &Wish) -> Result<Tape> {
        unsafe {
            let mf = Mf::new()?;
            let mut device = None;
            let mut kinds =
                [(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT), (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_FLAG(0)), (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_FLAG(0))]
                    .into_iter();
            let mut real = true;
            while device.is_none() {
                let Some((kind, more)) = kinds.next() else { return Err(Error::new(E_FAIL, "There is no graphics device")) };
                let _ = D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | more, None, D3D11_SDK_VERSION, Some(&mut device), None, None);
                real = kind == D3D_DRIVER_TYPE_HARDWARE && more == D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
            }
            let device = device.unwrap();
            let context = device.GetImmediateContext()?;
            // The encoder works with it on its own threads.
            let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);

            let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(HMONITOR(w.monitor as _))?;
            let full = item.Size()?;
            let size = (full.Width.max(2) as u32, full.Height.max(2) as u32);
            let ours: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&ours, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, full)?;
            let session = pool.CreateCaptureSession(&item)?;
            // Without the yellow frame, where Windows can do that.
            if GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless).and_then(|a| a.join()).is_ok() {
                let _ = session.SetIsBorderRequired(false);
            }
            let fps = w.fps.clamp(5, 60);
            let _ = session.SetMinUpdateInterval(TimeSpan { Duration: 10_000_000 / fps as i64 / 2 });

            let mut ears = vec![];
            // A computer without speakers or a microphone still gets its picture.
            for (_, mic) in [(w.sound, false), (w.microphone, true)].into_iter().filter(|x| x.0) {
                ears.extend(Ear::new(mic));
            }
            if let Some(dir) = w.file.parent() {
                std::fs::create_dir_all(dir).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
            }
            // The graphics card first; if its encoder does not want to, the one of Windows.
            let mut made = Err(Error::from(E_FAIL));
            for card in [true, false] {
                if card && !real {
                    continue;
                }
                made = writer(&mf, card.then_some(&device), w, size, fps, !ears.is_empty());
                if made.is_ok() {
                    break;
                }
            }
            let (writer, picture, sound) = made?;
            session.StartCapture()?;
            Ok(Tape { mf, device, context, pool, session, writer, picture, sound, ears, size, seen: None, long: 10_000_000 / fps as i64, past: Duration::ZERO, since: None, last: -1, written: 0 })
        }
    }
    fn now(&self) -> Duration {
        self.past + self.since.map_or(Duration::ZERO, |s| s.elapsed())
    }
    fn pause(&mut self, on: bool) {
        if on {
            self.past = self.now();
            self.since = None;
        } else if self.since.is_none() && self.seen.is_some() {
            self.since = Some(Instant::now());
            for e in &mut self.ears {
                let _ = e.listen(None);
            }
        }
    }
    /// The newest picture of the screen. While nothing moves there is none, and the last one stays.
    fn look(&mut self) -> Result<()> {
        unsafe {
            let mut frame = None;
            while let Ok(f) = self.pool.TryGetNextFrame() {
                frame = Some(f);
            }
            let Some(f) = frame else { return Ok(()) };
            let from: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let (mut d, mut t) = (D3D11_TEXTURE2D_DESC::default(), None);
            from.GetDesc(&mut d);
            let have = (d.Width.min(self.size.0), d.Height.min(self.size.1));
            // The encoder may still be reading the last one, so every picture gets its own.
            (d.Width, d.Height, d.MiscFlags, d.CPUAccessFlags) = (self.size.0, self.size.1, 0, 0);
            (d.Usage, d.BindFlags) = (D3D11_USAGE_DEFAULT, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32);
            self.device.CreateTexture2D(&d, None, Some(&mut t))?;
            let t = t.unwrap();
            let part = D3D11_BOX { left: 0, top: 0, front: 0, right: have.0, bottom: have.1, back: 1 };
            self.context.CopySubresourceRegion(&t, 0, 0, 0, 0, &from, 0, Some(&part));
            if self.seen.replace(t).is_none() && self.since.is_none() {
                // Time begins with the first picture.
                self.since = Some(Instant::now());
                for e in &mut self.ears {
                    let _ = e.listen(None);
                }
            }
            let _ = f.Close();
            Ok(())
        }
    }
    fn step(&mut self) -> Result<()> {
        self.look()?;
        if self.since.is_none() {
            for e in &mut self.ears {
                let _ = e.listen(None);
            }
            return Ok(());
        }
        let now = self.now();
        let at = ticks(now);
        if at > self.last {
            let Some(t) = &self.seen else { return Ok(()) };
            let s = self.mf.sample(&self.mf.picture(t)?, at, self.long)?;
            unsafe { self.writer.WriteSample(self.picture, &s)? };
            self.last = at;
        }
        self.hear(now, now.saturating_sub(BEHIND))
    }
    /// Write the sound up to that time.
    fn hear(&mut self, now: Duration, until: Duration) -> Result<()> {
        let Some(stream) = self.sound else { return Ok(()) };
        let ahead = frames(now).saturating_sub(self.written);
        // A headset that is pulled out ends its sound, not the video.
        self.ears.retain_mut(|e| e.listen(Some(ahead)).is_ok());
        let n = frames(until).saturating_sub(self.written);
        if n == 0 {
            return Ok(());
        }
        let pcm = mix(&mut self.ears.iter_mut().map(|e| &mut e.heard).collect::<Vec<_>>(), n);
        let time = |f: usize| f as i64 * 10_000_000 / RATE as i64;
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        let s = self.mf.sample(&self.mf.memory(&bytes)?, time(self.written), time(n))?;
        unsafe { self.writer.WriteSample(stream, &s)? };
        self.written += n;
        Ok(())
    }
    fn finish(mut self) -> Result<()> {
        if self.since.is_some() {
            let now = self.now();
            let _ = self.hear(now, now);
        }
        if self.last < 0 {
            return Err(Error::new(E_FAIL, "Windows gave no picture of that screen"));
        }
        unsafe { self.writer.Finalize() }
    }
}
impl Drop for Tape {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

fn writer(mf: &Mf, card: Option<&ID3D11Device>, w: &Wish, size: (u32, u32), fps: u32, sound: bool) -> Result<(IMFSinkWriter, u32, Option<u32>)> {
    unsafe {
        let a = mf.attributes()?;
        if let Some(d) = card {
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &mf.manager(d)?)?;
        }
        let file = mf.writer(&w.file, &a)?;
        let two = |a: u32, b: u32| (a as u64) << 32 | b as u64;
        let out = fit(size.0, size.1, w.most);
        let video = |kind: &GUID, (w, h): (u32, u32)| -> Result<IMFMediaType> {
            let t = mf.media()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, kind)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, two(w, h))?;
            t.SetUINT64(&MF_MT_FRAME_RATE, two(fps, 1))?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, two(1, 1))?;
            Ok(t)
        };
        let to = video(&MFVideoFormat_H264, out)?;
        // About 8 Mbit/s for a full HD screen at 30 pictures a second.
        let bits = (out.0 as f64 * out.1 as f64 * fps as f64 * 0.13).clamp(1.5e6, 60e6);
        to.SetUINT32(&MF_MT_AVG_BITRATE, bits as u32)?;
        to.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
        let picture = file.AddStream(&to)?;
        let from = video(&MFVideoFormat_RGB32, size)?;
        from.SetUINT32(&MF_MT_DEFAULT_STRIDE, size.0 * 4)?;
        file.SetInputMediaType(picture, &from, None)?;
        let sound = if sound {
            let kind = |k: &GUID| -> Result<IMFMediaType> {
                let t = mf.media()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                t.SetGUID(&MF_MT_SUBTYPE, k)?;
                t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, CHANNELS as u32)?;
                Ok(t)
            };
            let to = kind(&MFAudioFormat_AAC)?;
            to.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?;
            let i = file.AddStream(&to)?;
            let from = kind(&MFAudioFormat_PCM)?;
            from.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, CHANNELS as u32 * 2)?;
            from.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * CHANNELS as u32 * 2)?;
            file.SetInputMediaType(i, &from, None)?;
            Some(i)
        } else {
            None
        };
        file.BeginWriting()?;
        Ok((file, picture, sound))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};

    #[test]
    fn a_picture_keeps_its_shape_and_has_even_sides() {
        assert_eq!(fit(1920, 1080, MOST), (1920, 1080));
        assert_eq!(fit(1366, 767, MOST), (1366, 766));
        assert_eq!(fit(5120, 1440, MOST), (4096, 1152));
    }
    #[test]
    fn sounds_are_laid_over_each_other() {
        let (mut a, mut b) = (VecDeque::from(vec![1, 2, 3, 4, 5]), VecDeque::from(vec![i16::MAX, 1]));
        assert_eq!(mix(&mut [&mut a, &mut b], 2), [i16::MAX, 3, 3, 4]);
        assert_eq!((a.len(), b.len()), (1, 0));
    }
    /// Needs a real desktop: `cargo test -p smooth-platform record -- --ignored`.
    #[test]
    #[ignore]
    fn a_real_recording() {
        for (name, most) in [("smooth-record.mp4", MOST), ("smooth-record-small.mp4", (640, 640))] {
            let file = std::env::temp_dir().join(name);
            let (tx, rx) = channel();
            let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY).0 as isize };
            let r = start(Wish { monitor, file: file.clone(), fps: 30, sound: true, microphone: true, most }, std::sync::Arc::new(move |e| drop(tx.send(e))));
            let wait = Duration::from_secs(20);
            assert_eq!(rx.recv_timeout(wait), Ok(Event::Started));
            std::thread::sleep(Duration::from_secs(2));
            r.send(Cmd::Pause(true)).unwrap();
            std::thread::sleep(Duration::from_secs(3));
            r.send(Cmd::Pause(false)).unwrap();
            std::thread::sleep(Duration::from_secs(2));
            r.send(Cmd::Save).unwrap();
            assert_eq!(rx.recv_timeout(wait), Ok(Event::Saved(file.clone())));
            println!("{} {} bytes", file.display(), file.metadata().unwrap().len());
        }
    }
}
