//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, speed, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Theme, Tile};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;

pub(super) fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

/// Those that Control Centre shows. In Mac mode the menu bar has them.
fn centre_tray(st: &State) -> Vec<usize> {
    if st.cfg.mac.on && !st.cfg.mac.centre_tray {
        vec![]
    } else {
        tray(st)
    }
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

/// The room for what is playing.
const PLAYING: f32 = 126.0;
/// All the rest of the first page.
fn main_height(st: &State, ctx: Ctx) -> f32 {
    let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
    let n = centre_tray(st).len().div_ceil(TRAY_COLS) as f32;
    PAD * 2.0 + wide_height(st) + sliders * 48.0 + small_height(st) + if n > 0.0 { 28.0 + n * 42.0 + 8.0 } else { 0.0 } + 36.0
}
/// On a low screen the switches need all the room there is.
fn plays(st: &State, ctx: Ctx) -> bool {
    st.cfg.home.now_playing && main_height(st, ctx) + PLAYING <= ctx.h - 24.0
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => main_height(st, ctx) + if plays(st, ctx) { PLAYING } else { 0.0 },
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Network => PAD * 2.0 + 48.0 + 100.0 + 64.0 + 168.0 + 10.0 + 36.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Network => network(ui, a),
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, 17.0, if on { c.accent.alpha(0.24) } else { c.card });
    let s = ui.spot(r, &format!("{title}: {sub}"), 17.0, act);
    s.role = Role::Toggle(on);
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.circle(i.cx(), i.cy(), 18.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, i, 16.0, if on { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{title}: {}", tr("more")), 17.0, m);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { c.on_accent } else { c.dim });
    let s = ui.spot(r, label, 15.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

/// The tiles that are wanted and make sense on this computer.
fn chosen(st: &State, wide: bool) -> Vec<Tile> {
    let n = &st.net;
    let here = |t: &Tile| match t {
        Tile::Ethernet => n.ethernet.is_some(),
        // Without a radio it stands for the network in general, unless the cable has a tile already.
        Tile::Wifi => n.wifi.is_some() || n.ethernet.is_none(),
        _ => true,
    };
    st.cfg.home.tiles.iter().copied().filter(|t| t.wide() == wide && here(t)).collect()
}
fn small_height(st: &State) -> f32 {
    let rows = chosen(st, false).len().div_ceil(4) as f32;
    let h = if rows > 0.0 { rows * 74.0 + 4.0 } else { 0.0 };
    // The mixer needs some room of its own.
    if st.mixer {
        h.max(152.0)
    } else {
        h
    }
}
fn wide_height(st: &State) -> f32 {
    let rows = chosen(st, true).len().div_ceil(2) as f32;
    if rows > 0.0 {
        rows * 70.0 + 4.0
    } else {
        0.0
    }
}

fn big(ui: &mut Ui, r: Rect, t: Tile) {
    let st = ui.st;
    let n = &st.net;
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    let to = |q| Act::Open(What::Quick(q));
    match t {
        Tile::Wifi => match n.wifi {
            Some(on) => {
                let sub = if !on {
                    tr("Off")
                } else if n.wireless {
                    name
                } else {
                    tr("Not connected")
                };
                let glyph = if on && n.wireless { net_glyph(st) } else { g::WIFI[if on { 4 } else { 0 }] };
                wide(ui, r, glyph, "Wi-Fi", sub, on, Act::Wifi(!on), Some(to(Quick::Wifi)))
            }
            None => wide(ui, r, net_glyph(st), tr("Network"), name, n.online, to(Quick::Network), Some(to(Quick::Network))),
        },
        Tile::Ethernet => {
            let Some(e) = &n.ethernet else { return };
            let sub = match e {
                _ if !e.on => tr("Off"),
                _ if e.linked && !n.wireless => name,
                _ if e.linked => tr("Connected"),
                _ => "No cable",
            };
            wide(ui, r, g::ETHERNET, "Ethernet", sub, e.on, Act::Ethernet(e.name.clone(), !e.on), Some(to(Quick::Network)))
        }
        Tile::Speed => wide(ui, r, g::NETWORK, tr("Network"), &format!("↓ {}", speed(st.stats.down)), n.online, to(Quick::Network), Some(to(Quick::Network))),
        Tile::Bluetooth => {
            let bt = n.bluetooth.unwrap_or(false);
            let sub = match n.devices.iter().find(|d| d.connected) {
                _ if n.bluetooth.is_none() => tr("Not available"),
                _ if !bt => tr("Off"),
                Some(d) => &d.name,
                None => tr("On"),
            };
            wide(ui, r, g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| to(Quick::Bluetooth)))
        }
        Tile::Sound => {
            let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
            let glyph = if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER };
            wide(ui, r, glyph, tr("Sound"), out.map_or(tr("No output"), |d| &d.name), !st.sound.muted && out.is_some(), Act::Mute, Some(to(Quick::Sound)))
        }
        _ => {
            let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
            let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
            wide(ui, r, if saver { g::LEAF } else { g::SPEED }, tr("Power"), plan, saver, to(Quick::Power), Some(to(Quick::Power)))
        }
    }
}

/// How fast, and who this computer is on the network.
fn network(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Network"), None);
    let r = a.cut_top(92.0);
    a.cut_top(8.0);
    ui.card(r);
    let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
    for (down, col) in [(true, c.accent), (false, c.good)] {
        let mut h: Vec<f32> = st.traffic.iter().map(|t| if down { t.0 } else { t.1 } / peak).collect();
        while h.len() < 60 {
            h.insert(0, 0.0);
        }
        ui.p.chart(r.inset(12.0, 12.0), &h, 2.0, col, down);
    }
    for (r, (l, v, col)) in a.cut_top(56.0).columns(2, 8.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
        ui.card(r);
        ui.p.circle(r.x + 16.0, r.y + 18.0, 4.0, col);
        ui.text(l, rect(r.x + 27.0, r.y + 9.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
        ui.text(&speed(v), rect(r.x + 14.0, r.y + 28.0, r.w - 20.0, 20.0), 14.5, 600, c.text);
    }
    a.cut_top(8.0);
    let (n, p) = (&st.net, st.provider.as_ref());
    let wait = if n.online { "Looking…" } else { tr("Not connected") };
    let kind = if n.name.is_empty() {
        ""
    } else if n.wireless {
        "Wi-Fi"
    } else {
        "Ethernet"
    };
    let rows = [
        ("Connection", if n.name.is_empty() { tr("Not connected").to_string() } else { format!("{} · {kind}", n.name) }, false),
        ("Local IP", n.address.clone(), true),
        ("Public IP", p.map_or(wait.into(), |p| p.address.clone()), p.is_some()),
        ("ISP", p.map_or(wait.into(), |p| p.name.clone()), p.is_some()),
        ("Location", p.map_or(wait.into(), |p| p.place.clone()), false),
    ];
    let card = a.cut_top(rows.len() as f32 * 32.0 + 8.0);
    ui.card(card);
    let mut q = card.inset(0.0, 4.0);
    for (l, v, copy) in rows {
        let r = q.cut_top(32.0);
        if copy && !v.is_empty() {
            let s = ui.spot(r.inset(4.0, 0.0), &format!("{l}: {v}"), 10.0, Act::Copy(v.clone()));
            s.tip = Some(tr("Copy").into());
        }
        let mut t = r.inset(14.0, 0.0);
        ui.text(l, t.cut_left(92.0), 12.5, 400, c.dim);
        ui.right(&v, t, 12.5, 600, c.text);
    }
    a.cut_top(10.0);
    ui.button(a.cut_top(36.0), None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network".into()));
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tiles = chosen(st, true);
    for pair in tiles.chunks(2) {
        let row = a.cut_top(62.0);
        a.cut_top(8.0);
        // One that is left over takes the whole row.
        for (t, r) in pair.iter().zip(row.columns(pair.len(), 8.0)) {
            big(ui, r, *t);
        }
    }
    if !tiles.is_empty() {
        a.cut_top(4.0);
    }
    if let Some(s) = brightness(st, ui.ctx) {
        ui.slider(a.cut_top(38.0), s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        a.cut_top(10.0);
    }
    let mut volume = a.cut_top(38.0);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    ui.slider(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(10.0);

    let label = tr("Volume mixer");
    let toggle = ui.icon_button(button, if st.mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
    toggle.role = Role::Toggle(st.mixer);
    toggle.tip = Some(label.into());

    // Use the tile area so the volume control and the tray stay under the pointer.
    let mut tiles = a.cut_top(small_height(st));
    if st.mixer {
        ui.text(label, tiles.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        tiles.cut_bottom(12.0);
        ui.out.body = Some((tiles, session_height(st)));
    } else {
        shortcuts(ui, tiles);
    }
    if plays(st, ui.ctx) {
        let r = a.cut_top(116.0);
        a.cut_top(10.0);
        if st.track.is_some() {
            super::home::media(ui, r);
        } else {
            ui.card(r);
            ui.empty(r, g::MUSIC, "Nothing is playing", "Music and videos from any app or browser show up here");
        }
    }
    let icons = centre_tray(st);
    if !icons.is_empty() {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
        a.cut_top(8.0);
    }
    let mut foot = a.cut_top(36.0);
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::EDIT, "Edit tiles", Act::Open(What::Settings(Page::Home)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let link = |u: &str| Act::Url(u.into());
    for row in chosen(st, false).chunks(4) {
        for (t, r) in row.iter().zip(a.cut_top(66.0).columns(4, 8.0)) {
            let (glyph, on, act) = match t {
                Tile::Quiet => (g::BELL, Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
                Tile::Focus => (g::FOCUS, Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
                Tile::Dark => {
                    let dark = c.dark;
                    (g::BRUSH, Some(dark), Act::Set(Rc::new(move |c| c.look.theme = if dark { Theme::Light } else { Theme::Dark })))
                }
                Tile::Music => (g::MUSIC, Some(st.cfg.look.music_bar), Act::Set(Rc::new(|c| c.look.music_bar ^= true))),
                Tile::Phone => (g::PHONE, st.cfg.tools.phone.then_some(true), Act::Open(What::Phone)),
                Tile::Screenshot => (g::PICTURE, None, Act::Shoot(None)),
                Tile::Picker => (g::PICKER, None, Act::ColorPicker),
                Tile::NightLight => (g::NIGHT, None, link("ms-settings:nightlight")),
                Tile::Cast => (g::CAST, None, link("ms-settings-connectabledevices:devicediscovery")),
                Tile::Accessibility => (g::ACCESS, None, link("ms-settings:easeofaccess")),
                Tile::Record if st.rec.is_some() => (g::STOP, Some(true), Act::RecordSave),
                Tile::Record => (g::RECORD, None, Act::Record),
                Tile::Clipboard => (g::STASH, None, Act::Open(What::Clips)),
                Tile::Wallpaper => (g::BRUSH, None, Act::Open(What::Widget(smooth_core::config::Island::Wallpaper))),
                _ => (g::SCREEN, None, Act::Open(What::Settings(if st.cfg.mac.on { Page::Displays } else { Page::Bar }))),
            };
            let name = if *t == Tile::Dark && !c.dark { tr("Light") } else { tile_name(*t) };
            small(ui, r, glyph, if *t == Tile::Record && st.rec.is_some() { "Save" } else { name }, on, act);
            // A right click offers the other ways.
            if let (Some(s), Some(m)) = (
                ui.out.spots.last_mut(),
                match t {
                    Tile::Screenshot => Some(Menu::Shots),
                    Tile::Record => Some(Menu::Record),
                    _ => None,
                },
            ) {
                s.alt = Act::Open(What::Menu(m));
            }
        }
        a.cut_top(8.0);
    }
}
pub fn tile_name(t: Tile) -> &'static str {
    match t {
        Tile::Wifi => "Wi-Fi",
        Tile::Ethernet => "Ethernet",
        Tile::Bluetooth => "Bluetooth",
        Tile::Sound => tr("Sound"),
        Tile::Power => tr("Power"),
        Tile::Speed => "Network speed",
        Tile::Quiet => tr("Quiet"),
        Tile::Focus => tr("Focus"),
        Tile::Dark => tr("Dark"),
        Tile::Screenshot => tr("Screenshot"),
        Tile::Picker => tr("Colour picker"),
        Tile::NightLight => tr("Night light"),
        Tile::Cast => tr("Cast"),
        Tile::Accessibility => tr("Accessibility"),
        Tile::Record => "Record",
        Tile::Music => "Music mode",
        Tile::Phone => "iPhone",
        Tile::Clipboard => tr("Clipboard"),
        Tile::Wallpaper => tr("Wallpaper"),
        Tile::Displays => "Displays",
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
