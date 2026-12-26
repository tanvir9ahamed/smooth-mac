//! An iPhone that is paired with this computer: its notifications and calls, over Bluetooth.
//!
//! iOS hands these to any paired computer that asks, once "Share System Notifications" is on for it. Nothing
//! has to be installed on the phone, and nothing leaves the room.
use crate::Post;
use smooth_core::ancs::{self, Item, Talk};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::GenericAttributeProfile::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::DeviceInformation;
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, DataWriter, IBuffer};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    /// Looking through what is paired.
    #[default]
    Looking,
    /// Bluetooth is off, or this computer has none.
    Off,
    /// No phone is paired.
    Alone,
    /// One is paired, but it is not here or does not share its notifications.
    Silent,
    On,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phone {
    pub stage: Stage,
    /// What the phone calls itself.
    pub name: String,
    /// The newest first.
    pub items: Vec<Item>,
}
#[derive(Clone, Debug)]
pub enum Event {
    Phone(Phone),
    /// This has just come, and is worth telling.
    New(Item),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Try again now.
    Look,
    /// Answer or decline a call, or do what the notification offers.
    Answer(u32, bool),
    Hint(Vec<u8>),
    Data(Vec<u8>),
    /// The phone came or went.
    Link,
    Stop,
}

/// It ends with `Cmd::Stop`.
pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("phone", move || run(&post, &own, &rx));
    tx
}

/// How long until the next try when there was nothing, and at the most.
const AGAIN: Duration = Duration::from_secs(8);
const RARELY: Duration = Duration::from_secs(60);
/// The phone answers at once or not at all.
const ANSWER: Duration = Duration::from_secs(4);

fn run(post: &Post<Event>, tx: &Sender<Cmd>, rx: &Receiver<Cmd>) {
    let mut wait = AGAIN;
    let mut told = Phone::default();
    let mut tell = |p: Phone| {
        if p != told {
            told = p.clone();
            post(Event::Phone(p));
        }
    };
    loop {
        let (stage, name) = match find(tx) {
            Ok(link) => {
                wait = AGAIN;
                let name = link.name.clone();
                match talk(&link, rx, post, &mut tell) {
                    End::Stop => return,
                    End::Lost => (Stage::Silent, name),
                }
            }
            Err(e) => e,
        };
        tell(Phone { stage, name, items: vec![] });
        let until = Instant::now() + wait;
        loop {
            match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Cmd::Look | Cmd::Link) => {
                    wait = AGAIN;
                    break;
                }
                // Leftovers of the last connection.
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {
                    wait = (wait * 2).min(RARELY);
                    break;
                }
            }
        }
    }
}

struct Link {
    device: BluetoothLEDevice,
    service: GattDeviceService,
    control: GattCharacteristic,
    source: GattCharacteristic,
    data: GattCharacteristic,
    tokens: (i64, i64, i64),
    name: String,
}
impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.source.RemoveValueChanged(self.tokens.0);
        let _ = self.data.RemoveValueChanged(self.tokens.1);
        let _ = self.device.RemoveConnectionStatusChanged(self.tokens.2);
        let _ = self.service.Close();
        let _ = self.device.Close();
    }
}

fn bytes(b: &IBuffer) -> Result<Vec<u8>> {
    let mut v = vec![0; b.Length()? as usize];
    DataReader::FromBuffer(b)?.ReadBytes(&mut v)?;
    Ok(v)
}
fn buffer(b: &[u8]) -> Result<IBuffer> {
    let w = DataWriter::new()?;
    w.WriteBytes(b)?;
    w.DetachBuffer()
}

/// The phone among what is paired, ready to talk. Otherwise what is missing.
fn find(tx: &Sender<Cmd>) -> std::result::Result<Link, (Stage, String)> {
    let radio = || -> Result<bool> { Ok(BluetoothAdapter::GetDefaultAsync()?.join()?.GetRadioAsync()?.join()?.State()? == windows::Devices::Radios::RadioState::On) };
    if !radio().unwrap_or(false) {
        return Err((Stage::Off, String::new()));
    }
    let mut all: Vec<(u64, String, BluetoothLEDevice)> = vec![];
    let mut add = |d: BluetoothLEDevice, name: String| {
        if let Ok(a) = d.BluetoothAddress() {
            if !all.iter().any(|x| x.0 == a) {
                all.push((a, name, d));
            }
        }
    };
    let list = |s: Result<HSTRING>| -> Result<Vec<DeviceInformation>> { Ok(DeviceInformation::FindAllAsyncAqsFilter(&s?)?.join()?.into_iter().collect()) };
    for i in list(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default() {
        if let Ok(d) = i.Id().and_then(|id| BluetoothLEDevice::FromIdAsync(&id)?.join()) {
            add(d, i.Name().unwrap_or_default().to_string());
        }
    }
    // A phone is often paired the classic way only, and answers the other one at the same address.
    for i in list(BluetoothDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default() {
        let low = || -> Result<BluetoothLEDevice> { BluetoothLEDevice::FromBluetoothAddressAsync(BluetoothDevice::FromIdAsync(&i.Id()?)?.join()?.BluetoothAddress()?)?.join() };
        if let Ok(d) = low() {
            add(d, i.Name().unwrap_or_default().to_string());
        }
    }
    let mut silent = None;
    for (_, name, d) in all {
        let phone = name.to_lowercase().contains("iphone") || name.to_lowercase().contains("ipad");
        match open(&d, &name, tx) {
            Ok(l) => return Ok(l),
            Err(_) => {
                let _ = d.Close();
                // The name is the owner's to choose, so any other device may still be the one.
                if phone && silent.is_none() {
                    silent = Some(name);
                }
            }
        }
    }
    Err(silent.map_or((Stage::Alone, String::new()), |n| (Stage::Silent, n)))
}

fn open(d: &BluetoothLEDevice, name: &str, tx: &Sender<Cmd>) -> Result<Link> {
    let service = d
        .GetGattServicesForUuidWithCacheModeAsync(GUID::from_u128(ancs::SERVICE), BluetoothCacheMode::Uncached)?
        .join()?
        .Services()?
        .into_iter()
        .next()
        .ok_or_else(|| Error::from(windows::Win32::Foundation::E_FAIL))?;
    // Stay in touch, also when neither of us has anything to say.
    if let Ok(s) = service.Session() {
        let _ = s.SetMaintainConnection(true);
    }
    let part = |id: u128| -> Result<GattCharacteristic> {
        let all = service.GetCharacteristicsForUuidWithCacheModeAsync(GUID::from_u128(id), BluetoothCacheMode::Uncached)?.join()?.Characteristics()?;
        all.into_iter().next().ok_or_else(|| windows::Win32::Foundation::E_ACCESSDENIED.into())
    };
    let (control, source, data) = (part(ancs::CONTROL)?, part(ancs::SOURCE)?, part(ancs::DATA)?);
    let listen = |c: &GattCharacteristic, f: fn(Vec<u8>) -> Cmd| -> Result<i64> {
        let tx = tx.clone();
        c.ValueChanged(&TypedEventHandler::new(move |_, e: Ref<GattValueChangedEventArgs>| {
            if let Some(e) = e.as_ref() {
                let _ = tx.send(f(bytes(&e.CharacteristicValue()?)?));
            }
            Ok(())
        }))
    };
    let send = tx.clone();
    let tokens = (
        listen(&source, Cmd::Hint)?,
        listen(&data, Cmd::Data)?,
        d.ConnectionStatusChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Link);
            Ok(())
        }))?,
    );
    let link = Link { device: d.clone(), service, control, source, data, tokens, name: name.into() };
    // The answers first, so that none is missed once the phone begins.
    for c in [&link.data, &link.source] {
        let s = c.WriteClientCharacteristicConfigurationDescriptorAsync(GattClientCharacteristicConfigurationDescriptorValue::Notify)?.join()?;
        if s != GattCommunicationStatus::Success {
            return Err(windows::Win32::Foundation::E_ACCESSDENIED.into());
        }
    }
    Ok(link)
}

enum End {
    Stop,
    Lost,
}
fn talk(l: &Link, rx: &Receiver<Cmd>, post: &Post<Event>, tell: &mut impl FnMut(Phone)) -> End {
    let mut t = Talk::default();
    let mut asked: Option<Instant> = None;
    let mut news = true;
    loop {
        if news {
            tell(Phone { stage: Stage::On, name: l.name.clone(), items: t.items.clone() });
            news = false;
        }
        while let Some(q) = t.ask() {
            if write(l, &q) {
                asked = Some(Instant::now() + ANSWER);
            } else {
                t.give_up();
            }
        }
        let wait = asked.map_or(RARELY, |a| a.saturating_duration_since(Instant::now()));
        match rx.recv_timeout(wait) {
            Ok(Cmd::Hint(b)) => news = ancs::hint(&b).is_some_and(|h| t.heard(h)),
            Ok(Cmd::Data(b)) => {
                let item = t.data(&b, crate::util::now());
                news = true;
                if let Some(i) = item.filter(|i| !i.old) {
                    post(Event::New(i));
                }
            }
            Ok(Cmd::Answer(id, yes)) => {
                write(l, &ancs::answer(id, yes));
            }
            Ok(Cmd::Link) => {
                if l.device.ConnectionStatus().is_ok_and(|s| s == BluetoothConnectionStatus::Disconnected) {
                    return End::Lost;
                }
            }
            Ok(Cmd::Look) => {}
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => return End::Stop,
            Err(RecvTimeoutError::Timeout) => {
                if asked.take().is_some() {
                    t.give_up();
                }
            }
        }
    }
}
/// `false` when the phone does not take it, as for a notification that is gone.
fn write(l: &Link, q: &[u8]) -> bool {
    let go = || -> Result<GattCommunicationStatus> { l.control.WriteValueWithOptionAsync(&buffer(q)?, GattWriteOption::WriteWithResponse)?.join() };
    go().is_ok_and(|s| s == GattCommunicationStatus::Success)
}
