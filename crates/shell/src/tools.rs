//! Screenshots, recordings of the screen, and the iPhone.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::jobs::{self, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Config, Tools};
use smooth_platform::{apps, keys, notify, phone, record, util};
use std::time::{Duration, Instant};

/// How long a call stays in the island when the phone does not say that it is over.
const RINGS: Duration = Duration::from_secs(60);
/// A free program that lets an iPhone show its screen here.
const AIRPLAY: &str = "https://github.com/leapbtw/uxplay-windows/releases/latest";

impl App {
    // Which program does it.

    /// Take the app of that name for something.
    pub fn choose_app(&mut self, name: &str, what: &str, set: impl Fn(&mut Config, String)) {
        let t = name.trim().to_lowercase();
        if t.is_empty() {
            return;
        }
        let of = |f: &dyn Fn(&str) -> bool| self.st.apps.iter().find(|a| f(&a.name.to_lowercase())).map(|a| a.id.clone());
        match of(&|n| n == t).or_else(|| of(&|n| n.contains(&t))) {
            Some(id) => self.set(|c| set(c, id)),
            None => self.say(what, "There is no app of that name"),
        }
    }
    pub fn choose_keys(&mut self, typed: String, set: impl Fn(&mut Config, String)) {
        if typed.is_empty() || keys::is_chord(&typed) {
            self.set(|c| set(c, typed));
        } else {
            self.say("That is no shortcut", "Write it like Ctrl+Shift+R or F9");
        }
    }
    /// Is that app there to hear a shortcut? It may have nothing but an icon in the background.
    fn runs(&self, id: &str) -> bool {
        let file = |p: &str| util::file_stem(p).to_lowercase();
        let own = self.st.app(id).map(|a| file(&a.target)).filter(|f| !f.is_empty());
        self.st.owner.values().any(|o| o == id) || own.is_some_and(|f| self.st.tray.iter().any(|t| util::process_path(smooth_platform::tray::owner_pid(t)).is_some_and(|p| file(&p) == f)))
    }
    /// Press a shortcut once our own panels are gone.
    fn press_soon(&mut self, chord: &str) {
        self.close(false);
        let chord = chord.to_string();
        util::thread("keys", move || {
            std::thread::sleep(Duration::from_millis(300));
            keys::chord(&chord);
        });
    }

    // Screenshots.

    pub fn shoot(&mut self, how: Option<String>, at: At) {
        let how = how.unwrap_or_else(|| self.st.cfg.tools.screenshot.clone());
        if how == Tools::SCREEN {
            self.close(false);
            if let Some(s) = self.screen(at.monitor) {
                jobs::still(&self.link, s.m.clone());
            }
        } else if self.st.app(&how).is_some() {
            let keys = self.st.cfg.tools.screenshot_keys.clone();
            // The shortcut is that of the chosen app, not of any other.
            if !keys.is_empty() && how == self.st.cfg.tools.screenshot && self.runs(&how) {
                self.press_soon(&keys);
            } else {
                self.launch(how, false);
            }
        } else {
            self.act(Act::Url("ms-screenclip:".into()), at);
        }
    }

    // Recordings.

    pub fn record(&mut self, at: At) {
        if self.st.rec.is_some() {
            return self.record_save();
        }
        let id = self.st.cfg.general.recorder.clone();
        if id == Tools::WINDOWS {
            self.close(false);
            // Once our panel is gone and the program below has the keyboard again.
            util::thread("record", || {
                std::thread::sleep(Duration::from_millis(250));
                keys::record_screen();
            });
        } else if self.st.app(&id).is_some() {
            let start = self.st.cfg.tools.record_start.clone();
            if start.is_empty() {
                self.app(&id, at.monitor);
            } else if self.runs(&id) {
                self.press_soon(&start);
                self.begin(false);
            } else {
                let name = self.st.app_name(&id);
                self.launch(id, false);
                self.say(&format!("{name} is starting"), "Press Record again when it is ready");
            }
        } else if self.st.displays.len() > 1 {
            self.act(Act::Open(What::Menu(Menu::Record)), at);
        } else {
            self.record_screen(at.monitor);
        }
    }
    fn begin(&mut self, own: bool) {
        // Ours begins to count with its first picture.
        self.st.rec = Some(Rec { own, past: Duration::ZERO, since: Some(Instant::now()), saving: false });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER | topic::PILL | topic::VIEW;
    }
    pub fn record_screen(&mut self, monitor: isize) {
        if self.st.rec.is_some() {
            return;
        }
        self.close(false);
        let t = &self.st.cfg.tools;
        let file = apps::videos().join("Smooth").join(format!("Recording {}.mp4", smooth_core::date::stamp(util::local_now())));
        let wish = record::Wish { monitor, file, fps: if t.record_60 { 60 } else { 30 }, sound: t.record_sound, microphone: t.record_microphone, most: record::MOST };
        self.to.record = Some(record::start(wish, self.link.post(Msg::Recording)));
        self.begin(true);
    }
    pub fn record_pause(&mut self) {
        let Some(r) = &mut self.st.rec else { return };
        let on = !r.paused();
        r.pause(on);
        if r.own {
            if let Some(tx) = &self.to.record {
                let _ = tx.send(record::Cmd::Pause(on));
            }
        } else {
            let keys = self.st.cfg.tools.record_pause.clone();
            self.press_soon(&keys);
        }
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
    }
    pub fn record_save(&mut self) {
        let Some(r) = &mut self.st.rec else { return };
        if r.own {
            r.pause(true);
            r.saving = true;
            if let Some(tx) = self.to.record.take() {
                let _ = tx.send(record::Cmd::Save);
            }
        } else {
            let t = &self.st.cfg.tools;
            let keys = if t.record_save.is_empty() { &t.record_start } else { &t.record_save }.clone();
            self.st.rec = None;
            self.press_soon(&keys);
        }
        self.dirty |= topic::TIMER | topic::PILL | topic::VIEW;
    }
    pub fn recording(&mut self, e: record::Event) {
        match e {
            record::Event::Started => {
                if let Some(r) = self.st.rec.as_mut().filter(|r| !r.paused()) {
                    (r.past, r.since) = (Duration::ZERO, Some(Instant::now()));
                }
            }
            record::Event::Saved(file) => {
                self.st.rec = None;
                self.to.record = None;
                let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.say("Recording saved", &name);
                // A click plays it.
                if let Some(t) = &mut self.st.toast {
                    t.note.link = Some(file.to_string_lossy().into_owned());
                    t.until += Duration::from_secs(3);
                }
            }
            record::Event::Failed(why) => {
                self.st.rec = None;
                self.to.record = None;
                self.say("The recording did not work", &why);
            }
        }
        self.dirty |= topic::TIMER | topic::PILL | topic::VIEW;
    }

    // The iPhone.

    pub fn to_phone(&self, c: phone::Cmd) {
        if let Some(tx) = &self.to.phone {
            let _ = tx.send(c);
        }
    }
    pub fn listen_to_phone(&mut self, on: bool) {
        self.to_phone(phone::Cmd::Stop);
        self.to.phone = on.then(|| phone::start(self.link.post(Msg::Phone)));
        self.st.phone = Default::default();
        self.dirty |= topic::NOTES;
    }
    pub fn phone_says(&mut self, e: phone::Event) {
        if self.to.phone.is_none() {
            return;
        }
        match e {
            phone::Event::Phone(p) => {
                // A call that is taken or over does not ring here any longer.
                let rings = |id: u32| p.items.iter().any(|i| i.id == id && i.call);
                if self.st.toast.as_ref().is_some_and(|t| matches!(t.to, To::Phone(id, true) if !rings(id))) {
                    self.st.toast = None;
                }
                self.st.phone = p;
            }
            phone::Event::New(i) => {
                let note = notify::Note { id: 0, app: i.name, aumid: String::new(), title: i.title, body: i.body, at: i.at, face: None, link: None };
                if i.call {
                    if !self.quiet() {
                        crate::uia::announce(self, &format!("{} {}", note.title, note.body));
                        self.st.toast = Some(Toast { note, until: Instant::now() + RINGS, to: To::Phone(i.id, !i.yes.is_empty()) });
                    }
                } else if !i.silent {
                    let title = note.title.clone();
                    self.toast(note);
                    if let Some(t) = self.st.toast.as_mut().filter(|t| t.note.id == 0 && t.note.title == title) {
                        t.to = To::Phone(i.id, false);
                    }
                }
            }
        }
        self.dirty |= topic::NOTES | topic::PILL;
    }
    /// Get ready to show the screen of the phone.
    pub fn mirror(&mut self, at: At) {
        let chosen = self.st.cfg.tools.mirror.clone();
        let app = self.st.mirrors().iter().find(|a| a.id == chosen).or(self.st.mirrors().first()).map(|a| a.id.clone());
        match app {
            Some(id) => {
                self.launch(id, false);
                self.say("Now on the iPhone", "Control Centre › Screen Mirroring › this PC");
            }
            None => {
                self.act(Act::Url(AIRPLAY.into()), at);
                self.say("One free app is missing", "Install UxPlay from this page, then press Mirror again");
            }
        }
    }
}
