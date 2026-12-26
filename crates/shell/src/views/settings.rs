//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

pub fn height(st: &State) -> f32 {
    if st.cfg.mac.on {
        H + 50.0
    } else {
        H
    }
}

/// The names and colours a Mac has for them.
fn mac_page(p: Page) -> (char, &'static str, Color) {
    let (blue, grey, green, red, indigo) = (rgb(0x2f7cf6), rgb(0x7d8088), rgb(0x34b456), rgb(0xe8453c), rgb(0x5b5bd6));
    match p {
        Page::Wifi => (g::WIFI[4], "Wi-Fi", blue),
        Page::Bluetooth => (g::BLUETOOTH, "Bluetooth", blue),
        Page::Battery => (g::BATTERY[10], "Battery", green),
        Page::General => (g::SETTINGS, "General", grey),
        Page::Look => (g::BRUSH, "Appearance", rgb(0x2b2d33)),
        Page::Mac => (g::APPS, "Desktop & Dock", rgb(0x2b2d33)),
        Page::Bar => (g::HIDE, "Windows & Hiding", indigo),
        Page::Displays => (g::SUN, "Displays", blue),
        Page::Wallpaper => (g::PICTURE, "Wallpaper", rgb(0x2aa7c9)),
        Page::Home => (g::HOME, "Control Centre", grey),
        Page::Search => (g::SEARCH, "Spotlight", grey),
        Page::Alerts => (g::BELL, "Notifications", red),
        Page::Sound => (g::VOLUME[3], "Sound", rgb(0xe8447a)),
        Page::Keys => (g::KEYBOARD, "Keyboard", grey),
        Page::Feeds => (g::GLOBE, "Internet Accounts", blue),
        Page::Ai => (g::BOLT, "AI Limits", rgb(0xd97a2b)),
        Page::Privacy => (g::SHIELD, "Privacy & Security", blue),
        Page::About => (g::INFO, "About", grey),
    }
}

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::Mac => (g::SCREEN, "Mac mode"),
        Page::Wifi | Page::Bluetooth | Page::Sound | Page::Displays | Page::Battery | Page::Wallpaper => {
            let (glyph, name, _) = mac_page(p);
            (glyph, name)
        }
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

/// The sidebar of a Mac: three round buttons, who is using it, and the pages on coloured tiles.
fn sidebar(ui: &mut Ui, mut nav: Rect, p: Page) {
    let (st, c) = (ui.st, ui.c);
    let lights = nav.cut_top(30.0);
    for (i, col) in [rgb(0xff5f57), c.track, c.track].into_iter().enumerate() {
        ui.p.circle(lights.x + 12.0 + i as f32 * 20.0, lights.y + 10.0, 6.0, col);
    }
    ui.spot(rect(lights.x + 3.0, lights.y + 1.0, 18.0, 18.0), tr("Close"), 9.0, Act::Close);

    let me = nav.cut_top(46.0);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let pic = rect(me.x + 6.0, me.cy() - 17.0, 34.0, 34.0);
    ui.p.fill(pic, 17.0, c.accent);
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 15.0, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 9.0, me.y + 6.0, me.w - 52.0, 18.0), 13.0, 600, c.text);
    ui.text("Windows account", rect(pic.right() + 9.0, me.y + 23.0, me.w - 52.0, 16.0), 11.0, 400, c.dim);
    ui.spot(me, tr("Account settings"), 8.0, Act::Url("ms-settings:yourinfo".into()));

    let has = |x: &Page| *x != Page::Battery || st.battery.is_some() || st.mode.is_some() || !st.plans.is_empty() || p == Page::Battery;
    let gap = 9.0;
    let count = Page::MAC.iter().flat_map(|v| v.iter()).filter(|x| has(x)).count() as f32;
    let high = ((nav.h - gap * Page::MAC.len() as f32) / count).min(29.0);
    for group in Page::MAC {
        nav.cut_top(gap);
        for x in group.iter().copied().filter(has) {
            let r = nav.cut_top(high).inset(0.0, 0.5);
            let on = x == p;
            let (glyph, name, col) = mac_page(x);
            if on {
                ui.p.fill(r, 7.0, c.accent);
            }
            ui.spot(r, name, 7.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
            tile(ui.p, rect(r.x + 8.0, r.cy() - 11.0, 22.0, 22.0), glyph, col);
            ui.text(name, rect(r.x + 38.0, r.y, r.w - 44.0, r.h), 13.0, 400, if on { c.on_accent } else { c.text });
        }
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mac = ui.st.cfg.mac.on;
    let mut a = ui.p.area();
    if mac {
        let side = a.cut_left(NAV + 8.0);
        ui.p.fill(side.inset(8.0, 8.0), 20.0, c.well);
        sidebar(ui, side.inset(16.0, 16.0), p);
        return content(ui, a, p, mac_page(p).1);
    }
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    content(ui, a, p, page(p).1);
}

fn content(ui: &mut Ui, a: Rect, p: Page, title: &str) {
    let c = ui.c;
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    if !ui.st.cfg.mac.on {
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    }
    ui.text(title, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        // A Mac keeps its rows close together.
        let tight = if self.ui.st.cfg.mac.on { 2.0 } else { 0.0 };
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 } - 2.0 * tight).inset(0.0, 3.0 - tight);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::MenuBar => "Menu bar",
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let mac = cfg.mac.on;
    match p {
        Page::Mac => mac_rows(l),
        Page::Wifi | Page::Bluetooth | Page::Sound | Page::Displays | Page::Battery | Page::Wallpaper => system(l, p),
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            let to = |f: Finish| {
                Rc::new(move |c: &mut Config| {
                    c.look.finish = f;
                    // Only a picture can be bent; what is behind the window comes blurred from Windows.
                    c.look.glass = if f == Finish::Liquid { Glass::Wallpaper } else { Glass::Live };
                }) as Change
            };
            let on = cfg.look.finish;
            l.pick(
                "Material",
                "Liquid Glass is clear, bright at the edges, and bends the wallpaper",
                &[("Frosted", on == Finish::Frosted, to(Finish::Frosted)), ("Liquid Glass", on == Finish::Liquid, to(Finish::Liquid))],
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            themes(l);
            accent(l);
            glass_colour(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            l.toggle("Whole bar in the colour of the music", "While something plays", cfg.look.music_bar, |c| c.look.music_bar ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            if !mac {
                l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
                l.pick(
                    "Arrangement",
                    if cfg.bar.arrange == Arrange::Spread { "Left and right of the pill, out to the edges" } else { "" },
                    picks!(cfg.bar.arrange, bar.arrange; "Left and right" => Arrange::Spread, "In the middle" => Arrange::Together),
                );
            }
            displays(l);
            if cfg.on_every_screen() {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            if !mac {
                l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            }
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            if !mac {
                l.section(tr("Islands"));
                l.note("Drag islands along the bar to put them anywhere, or choose here. Drag the apps by the Start button.");
                if cfg.bar.arrange == Arrange::Spread {
                    places(l);
                    l.section("Shown on the bar");
                }
                l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
                for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                    let on = cfg.bar.order.contains(&i);
                    l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.add(i) })));
                }
                if cfg.bar.order.contains(&Island::Disk) {
                    l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
                }
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if mac {
                l.button("Size and magnification of the Dock", "", "Desktop & Dock", Act::Open(What::Settings(Page::Mac)));
            } else if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            tiles(l);
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.toggle("Now Playing in Control Centre", "Also what plays in a browser", cfg.home.now_playing, |c| c.home.now_playing ^= true);
            recorder(l);
            phone(l);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.section("Dynamic Island");
            l.toggle("Show notifications", "The pill grows for them and shrinks again", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            if cfg.alerts.in_pill {
                let s = cfg.alerts.seconds;
                percent_slider(l, "For how long", format!("{s} s"), (s as f32 - 1.0) / 29.0, Slide::NoteTime);
                l.pick("Size", "", picks!(cfg.alerts.size, alerts.size; "Small" => NoteSize::Compact, "Normal" => NoteSize::Normal, "Large" => NoteSize::Large));
            }
            l.toggle("Timer", "Counts down there while one runs", cfg.alerts.timer, |c| c.alerts.timer ^= true);
            l.toggle("Copied text", if cfg.feeds.clipboard { "Shows what you have just copied" } else { "Needs “Remember what I copy”, under Privacy" }, cfg.alerts.copied, |c| {
                c.alerts.copied ^= true
            });
            if cfg.alerts.copied {
                let s = cfg.alerts.copied_seconds;
                percent_slider(l, "Copied text stays for", format!("{s} s"), (s as f32 - 1.0) / 9.0, Slide::CopiedTime);
            }
            l.toggle("Music", "Title, cover and sound waves", cfg.alerts.music, |c| c.alerts.music ^= true);
            l.toggle("Island in the colour of the music", "Taken from the album cover", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            l.toggle("Whole bar in the colour of the music", "While something plays", cfg.look.music_bar, |c| c.look.music_bar ^= true);
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.add(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
            l.pick("Tell me every", "How much of a limit is used between two notifications", picks!(cfg.ai.steps, ai.steps; "Off" => 0, "10%" => 10, "25%" => 25, "50%" => 50));
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.note("The network page in Control Centre asks ipinfo.io for your public address and provider, only when you open it.");
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Everything about Mac mode.
fn mac_rows(l: &mut List) {
    let st = l.ui.st;
    let (cfg, m) = (&st.cfg, &st.cfg.mac);
    l.section("Mac mode");
    l.toggle("Mac mode", "A menu bar at the top and a Dock at the bottom of the screen", m.on, |c| c.mac.on ^= true);
    if !m.on {
        l.note("Your islands stay as they are and come back when you switch this off.");
        return;
    }
    displays(l);
    l.section("Dock");
    percent_slider(l, "Size", format!("{} px", m.dock_size as u32), (m.dock_size - Mac::DOCK_MIN) / (Mac::DOCK_MAX - Mac::DOCK_MIN), Slide::DockSize);
    l.toggle("Magnification", "Icons grow under the pointer", cfg.bar.magnify, |c| c.bar.magnify ^= true);
    if cfg.bar.magnify {
        percent_slider(l, "How much", format!("{:.1}×", m.dock_zoom), (m.dock_zoom - 1.0) / (Mac::ZOOM_MAX - 1.0), Slide::DockZoom);
    }
    l.pick(
        "Hide the Dock",
        "Touch the edge to show it. Never: always in view",
        picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
    );
    l.pick(
        "Apps in the Dock",
        "With more than one screen",
        picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
    );
    l.toggle("Always show the menu bar", "Off: it hides together with the Dock", m.keep_menu, |c| c.mac.keep_menu ^= true);
    l.toggle("Dots under open apps", "", m.dots, |c| c.mac.dots ^= true);
    l.toggle("Names while pointing", "", cfg.bar.labels, |c| c.bar.labels ^= true);
    l.toggle("Launchpad", "", m.launchpad, |c| c.mac.launchpad ^= true);
    l.toggle("System Settings", "", m.settings, |c| c.mac.settings ^= true);
    l.toggle("iPhone", "Notifications, calls, screen mirroring", m.phone, |c| c.mac.phone ^= true);
    l.toggle("Downloads", "", m.downloads, |c| c.mac.downloads ^= true);
    l.toggle("Trash", "Opens the Recycle Bin", m.trash, |c| c.mac.trash ^= true);
    l.section("Menu bar");
    l.toggle("File, Edit, Window, Go and View menus", "", m.menus, |c| c.mac.menus ^= true);
    l.toggle("Weather", if cfg.weather.town.is_some() { "" } else { "Choose a town under Internet Accounts first" }, m.show_weather, |c| c.mac.show_weather ^= true);
    l.toggle("Processor and memory", "", m.show_load, |c| c.mac.show_load ^= true);
    l.toggle("Network speed", "A click shows addresses and the provider", m.show_speed, |c| c.mac.show_speed ^= true);
    l.toggle("Now Playing", "", m.show_music, |c| c.mac.show_music ^= true);
    l.toggle("Tray icons", "Pinned ones stay in view, the arrow shows the others", m.show_tray, |c| c.mac.show_tray ^= true);
    l.toggle("Tray icons in Control Centre too", "", m.centre_tray, |c| c.mac.centre_tray ^= true);
    l.button("Which tray icons", "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
    l.toggle("Sound", "", m.show_volume, |c| c.mac.show_volume ^= true);
    if st.battery.is_some() {
        l.toggle("Battery percentage", "", m.show_percent, |c| c.mac.show_percent ^= true);
    }
    l.toggle("Spotlight", "", m.show_search, |c| c.mac.show_search ^= true);
    l.toggle("Date", "", m.show_date, |c| c.mac.show_date ^= true);
    l.section("Good to know");
    l.note("Other programs keep their own windows, buttons and menus: Windows does not let the menu bar take those over.");
}

fn percent_slider(l: &mut List, title: &str, says: String, value: f32, slide: Slide) {
    if let Some(q) = l.row(title, "", 270.0) {
        let r = rect(q.right() - 230.0, q.cy() - 13.0, 164.0, 26.0);
        l.ui.slider(r, value, None, title, slide);
        l.ui.right(&says, rect(q.right() - 60.0, q.y, 60.0, q.h), 12.5, 400, l.ui.c.text);
    }
}

/// What Windows is asked for: networks, sound, screens, power.
fn system(l: &mut List, p: Page) {
    let st = l.ui.st;
    let more = |l: &mut List, title: &str, to: &str| l.button(title, "", tr("Open settings"), Act::Url(format!("ms-settings:{to}")));
    match p {
        Page::Wifi => {
            match st.net.wifi {
                Some(on) => l.switch("Wi-Fi", if on { &st.net.name } else { "" }, on, Act::Wifi(!on)),
                None => l.note("This computer has no Wi-Fi."),
            }
            if st.net.wifi == Some(true) {
                l.section("Networks");
                if st.net.blocked {
                    more(l, "Windows wants the location permission before it lists networks", "privacy-location");
                } else if st.net.networks.is_empty() {
                    l.note("Looking for networks…");
                }
                for w in &st.net.networks {
                    let sub = match () {
                        _ if w.connected => tr("Connected"),
                        _ if st.net.failed.as_deref() == Some(&w.ssid) => tr("Could not connect"),
                        _ if w.known => "Known network",
                        _ if w.secure => "Needs a password",
                        _ => "Open network",
                    };
                    // The password is asked for where the field for it is.
                    let (label, act) = match () {
                        _ if w.connected => ("Disconnect", Act::Disconnect),
                        _ if w.secure && !w.known => ("Connect…", Act::Open(What::Quick(Quick::Wifi))),
                        _ => ("Connect", Act::Connect(w.ssid.clone(), false)),
                    };
                    l.button(&w.ssid, sub, label, act);
                }
            }
            l.section("Windows");
            more(l, "Advanced", "network-wifi");
        }
        Page::Bluetooth => {
            match st.net.bluetooth {
                Some(on) => l.switch("Bluetooth", "", on, Act::Bluetooth(!on)),
                None => l.note("This computer has no Bluetooth."),
            }
            if st.net.bluetooth == Some(true) {
                l.section("My Devices");
                for d in &st.net.devices {
                    let mut sub = if d.connected { tr("Connected") } else { tr("Paired") }.to_string();
                    if let Some(b) = d.battery {
                        sub = format!("{sub} · {}", smooth_core::i18n::percent(b));
                    }
                    l.row(&d.name, &sub, 0.0);
                }
            }
            l.section("Windows");
            more(l, "Add a device", "bluetooth");
        }
        Page::Sound => {
            l.section("Output");
            percent_slider(l, "Output volume", super::bar::percent(st.sound.volume), st.sound.volume, Slide::Volume);
            l.switch("Mute", "", st.sound.muted, Act::Mute);
            for d in &st.sound.devices {
                let on = d.id == st.sound.device;
                l.switch(&d.name, "", on, if on { Act::None } else { Act::Output(d.id.clone()) });
            }
            l.section("Windows");
            l.button("Volume of each app", "", "Show", Act::Open(What::Quick(Quick::Sound)));
            more(l, "Input and effects", "sound");
        }
        Page::Displays => {
            displays(l);
            l.section("Brightness");
            if st.screens.is_empty() {
                l.note("None of your screens lets its brightness be changed from here.");
            }
            for (i, s) in st.screens.iter().enumerate() {
                percent_slider(l, &format!("Display {}", i + 1), super::bar::percent(s.level), s.level, Slide::Brightness(s.monitor));
            }
            l.section("Windows");
            more(l, "Resolution and arrangement", "display");
            more(l, "Night Shift", "nightlight");
        }
        Page::Battery => {
            if let Some(b) = &st.battery {
                l.row("Battery", &format!("{}{}", smooth_core::i18n::percent(b.percent), if b.charging { " · Charging" } else { "" }), 0.0);
            }
            if !st.plans.is_empty() {
                l.section("Energy mode");
                for x in &st.plans {
                    l.switch(&x.name, "", x.active, if x.active { Act::None } else { Act::Plan(x.id) });
                }
            }
            l.section("Windows");
            more(l, "Sleep and energy", "powersleep");
        }
        _ => {
            l.button("Wallpaper", "Pictures on this PC", tr("Choose"), Act::Open(What::Widget(Island::Wallpaper)));
            more(l, "Slideshow and position", "personalization-background");
            more(l, "Lock Screen", "lockscreen");
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

/// What Control Centre holds.
fn tiles(l: &mut List) {
    let shown = &l.ui.st.cfg.home.tiles;
    l.section("Control Centre");
    for wide in [true, false] {
        let off = Tile::ALL.iter().filter(|t| !shown.contains(t));
        for t in shown.iter().chain(off).copied().filter(|t| t.wide() == wide) {
            let on = shown.contains(&t);
            let step = |right: bool| Rc::new(move |c: &mut Config| c.move_tile(t, right)) as Change;
            let turn = |to: bool| {
                Rc::new(move |c: &mut Config| {
                    if c.home.tiles.contains(&t) != to {
                        c.switch_tile(t);
                    }
                }) as Change
            };
            l.pick(super::quick::tile_name(t), "", &[("‹", false, step(false)), ("Shown", on, turn(true)), ("Hidden", !on, turn(false)), ("›", false, step(true))]);
        }
    }
    l.button("Tray icons on the bar", "Apps in the background, such as Telegram", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
}

/// Where each island is, and its place among its neighbours.
fn places(l: &mut List) {
    let bar = &l.ui.st.cfg.bar;
    for i in bar.order.iter().copied() {
        let z = bar.zone(i);
        let step = |right: bool| Rc::new(move |c: &mut Config| c.bar.nudge(i, right)) as Change;
        let to = |z: Zone| Rc::new(move |c: &mut Config| c.bar.put(i, z)) as Change;
        l.pick(
            island_name(i),
            "",
            &[
                ("‹", false, step(false)),
                ("Left", z == Zone::Left, to(Zone::Left)),
                ("Middle", z == Zone::Middle, to(Zone::Middle)),
                ("Right", z == Zone::Right, to(Zone::Right)),
                ("›", false, step(true)),
            ],
        );
    }
}

/// What the buttons in Control Centre take screenshots and record the screen with.
fn recorder(l: &mut List) {
    let st = l.ui.st;
    let tools = &st.cfg.tools;
    fn one(l: &mut List, title: &str, sub: &str, on: bool, f: impl Fn(&mut Config) + 'static) {
        l.switch(title, sub, on, if on { Act::None } else { Act::Set(Rc::new(f)) });
    }

    l.section("Screenshots");
    let (cur, known) = (&tools.screenshot, st.shooters());
    let app = known.iter().any(|a| a.id == *cur);
    let whole = *cur == Tools::SCREEN;
    one(l, "A part of the screen", "With the Snipping Tool of Windows", !app && !whole, |c| c.tools.screenshot.clear());
    one(l, "The whole screen, with the bar", "Goes to the clipboard and to Pictures › Screenshots", whole, |c| c.tools.screenshot = Tools::SCREEN.into());
    for a in known {
        let id = a.id.clone();
        one(l, &a.name, "", a.id == *cur, move |c| c.tools.screenshot = id.clone());
    }
    l.field("Another app", "Its name as in Start, then Enter", Field::Shooter, "Lightshot");
    if app {
        l.field("Its shortcut", "Then the button takes the picture at once", Field::ShotKeys, "Ctrl+Shift+4");
    }
    l.note("A right click on Screenshot or Record in Control Centre shows the other ways.");

    l.section("Screen recorder");
    let (cur, known) = (&st.cfg.general.recorder, st.recorders());
    let app = known.iter().any(|a| a.id == *cur);
    let windows = *cur == Tools::WINDOWS;
    one(l, "Smooth", "Time, Pause and Save in the island. Videos › Smooth", !app && !windows, |c| c.general.recorder.clear());
    one(l, "Windows (Win + Shift + R)", "Built into Windows 11", windows, |c| c.general.recorder = Tools::WINDOWS.into());
    for a in known {
        let id = a.id.clone();
        one(l, &a.name, "", a.id == *cur, move |c| c.general.recorder = id.clone());
    }
    l.field("Another app", "Its name as in Start, then Enter", Field::Recorder, "OBS");
    if app {
        l.field("Shortcut to start", "As set in that app", Field::RecordStart, "Ctrl+Alt+R");
        l.field("Shortcut to pause", "Leave empty if it has none", Field::RecordPause, "Ctrl+Alt+P");
        l.field("Shortcut to save", "Empty: the same as to start", Field::RecordSave, "Ctrl+Alt+S");
        l.note("With a shortcut to start, the island shows the time, Pause and Save for this app too. Without one the button opens the app.");
    } else if !windows {
        l.toggle("Record the sound", "What the speakers play", tools.record_sound, |c| c.tools.record_sound ^= true);
        l.toggle("Record the microphone", "", tools.record_microphone, |c| c.tools.record_microphone ^= true);
        l.toggle("60 pictures a second", "Smoother, and larger files", tools.record_60, |c| c.tools.record_60 ^= true);
    }
}

/// The iPhone.
fn phone(l: &mut List) {
    let st = l.ui.st;
    l.section("iPhone");
    l.toggle("Notifications and calls of the iPhone", "Over Bluetooth, from a phone that is paired with this PC", st.cfg.tools.phone, |c| c.tools.phone ^= true);
    if st.cfg.mac.on {
        l.toggle("iPhone in the Dock", "", st.cfg.mac.phone, |c| c.mac.phone ^= true);
    }
    l.button("How to connect", "", "Open", Act::Open(What::Phone));
    for a in st.mirrors() {
        let (on, id) = (st.cfg.tools.mirror == a.id || st.cfg.tools.mirror.is_empty() && st.mirrors()[0].id == a.id, a.id.clone());
        l.switch(&format!("Mirror the screen with {}", a.name), "", on, if on { Act::None } else { Act::Set(Rc::new(move |c| c.tools.mirror = id.clone())) });
    }
    l.field("Another app for mirroring", "Its name as in Start, then Enter", Field::Mirror, "AirServer");
}

/// Which screens are Smooth's, and which keep the taskbar of Windows.
fn displays(l: &mut List) {
    let st = l.ui.st;
    if st.displays.len() < 2 {
        return;
    }
    let mac = st.cfg.mac.on;
    let own = if mac { "Mac" } else { "Smooth" };
    l.section("What is on which display");
    let all: Rc<Vec<(String, bool)>> = Rc::new(st.displays.iter().map(|m| (m.name.clone(), m.primary)).collect());
    for (n, m) in st.displays.iter().enumerate() {
        let on = st.cfg.on_display(&m.name, m.primary);
        let (all, name) = (all.clone(), m.name.clone());
        let turn = |to: bool| {
            if to == on {
                Act::None
            } else {
                Act::Set(Rc::new({
                    let (all, name) = (all.clone(), name.clone());
                    move |c: &mut Config| c.switch_display(&all, &name)
                }))
            }
        };
        let title = format!("Display {}{}", n + 1, if m.primary { " (main)" } else { "" });
        l.choose(&title, &format!("{} × {}", m.w, m.h), &[(own.into(), on, turn(true)), ("Windows".into(), !on, turn(false))]);
    }
    l.note("Windows: that display keeps its normal taskbar. At least one display stays with Smooth.");
    let ours: Rc<Vec<String>> = Rc::new(st.our_displays().map(String::from).collect());
    if ours.len() < 2 {
        return;
    }
    let things: Vec<(Thing, &str)> = if mac {
        Part::ALL.iter().map(|p| (Thing::Part(*p), part_name(*p))).collect()
    } else {
        Island::ALL.iter().filter(|i| **i != Island::MenuBar).map(|i| (Thing::Island(*i), island_name(*i))).collect()
    };
    for (t, title) in things {
        let one = |(n, m): (usize, &smooth_platform::util::Monitor)| {
            let (ours, name) = (ours.clone(), m.name.clone());
            (format!("Display {}", n + 1), st.shows(m.id, t), Act::Set(Rc::new(move |c: &mut Config| c.switch_on(&ours, &name, t))))
        };
        let items: Vec<_> = st.displays.iter().enumerate().filter(|(_, m)| ours.contains(&m.name)).map(one).collect();
        l.choose(title, "", &items);
    }
    l.note("Click a display to show something there, or to take it away.");
}
fn part_name(p: Part) -> &'static str {
    match p {
        Part::TopBar => "Menu bar",
        Part::Dock => "Dock",
        Part::DynamicIsland => "Dynamic Island",
        Part::Load => "Processor and memory",
        Part::Speed => "Network speed",
        Part::Music => "Now Playing",
        Part::TrayIcons => "Pinned tray icons",
        Part::Sky => "Weather",
        Part::Loudness => "Sound",
        Part::Spotlight => "Spotlight",
    }
}

/// Accent and glass that go well together.
const THEMES: [(&str, &str, &str); 9] = [
    ("Follow the wallpaper", "", ""),
    ("Ocean", "#38bdf8", "#0369a1"),
    ("Midnight", "#818cf8", "#312e81"),
    ("Grape", "#c084fc", "#7e22ce"),
    ("Rose", "#fb7185", "#be185d"),
    ("Sunset", "#fb923c", "#c2410c"),
    ("Forest", "#4ade80", "#15803d"),
    ("Mint", "#2dd4bf", "#0f766e"),
    ("Graphite", "#d4d4d8", "#808080"),
];

fn themes(l: &mut List) {
    let st = l.ui.st;
    let look = &st.cfg.look;
    let Some(q) = l.row("Colour theme", THEMES.iter().find(|t| (t.1, t.2) == (look.accent.as_str(), look.glass_colour.as_str())).map_or("Your own", |t| t.0), 31.0 * THEMES.len() as f32 + 11.0) else {
        return;
    };
    let c = l.ui.c;
    let mut x = q.right() - 31.0 * THEMES.len() as f32;
    for (name, accent, glass) in THEMES {
        let r = rect(x + 3.0, q.cy() - 13.0, 26.0, 26.0);
        x += 31.0;
        let parse = |s| Color::parse(s).unwrap_or(st.accent);
        // The glass around, the accent within.
        l.ui.p.circle(r.cx(), r.cy(), 10.0, if glass.is_empty() { smooth_core::color::Palette::coloured(st.pal.dark, st.accent, 0.9, st.accent, 1.0).solid } else { parse(glass) });
        l.ui.p.circle(r.cx(), r.cy(), 5.5, parse(accent));
        if accent.is_empty() {
            l.ui.center("A", r, 9.0, 600, smooth_core::color::rgb(0x101014));
        }
        let on = (accent, glass) == (look.accent.as_str(), look.glass_colour.as_str());
        if on {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| (c.look.accent, c.look.glass_colour) = (accent.into(), glass.into())))).role = Role::Radio(on);
    }
}

/// A row of colours to choose from: value, letter on it, name, colour.
fn swatches(l: &mut List, title: &str, sub: &str, cur: &str, choices: &[(&str, &str, &str, Color)], set: fn(&mut Config, String)) {
    let Some(q) = l.row(title, sub, 31.0 * choices.len() as f32 + 11.0) else { return };
    let c = l.ui.c;
    let mut x = q.right();
    for (value, letter, name, col) in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        l.ui.p.circle(r.cx(), r.cy(), 10.0, *col);
        if !letter.is_empty() {
            let ink = if col.luminance() > 0.18 { smooth_core::color::rgb(0x101014) } else { Color::WHITE };
            l.ui.center(letter, r, 11.0, 600, ink);
        }
        if *value == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = value.to_string();
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| set(c, v.clone())))).role = Role::Radio(*value == cur);
    }
}

const COLOURS: [&str; 8] = ["#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];

fn accent(l: &mut List) {
    let st = l.ui.st;
    let windows = st.look.accent.map_or(st.accent, |c| smooth_core::color::readable(smooth_core::color::rgb(c)));
    let mut all = vec![("", "A", tr("Automatic"), st.accent), ("windows", "W", tr("As in Windows"), windows)];
    all.extend(COLOURS.map(|h| (h, "", h, Color::parse(h).unwrap_or(st.accent))));
    swatches(l, tr("Accent"), tr("Automatic follows the wallpaper"), &st.cfg.look.accent, &all, |c, v| c.look.accent = v);
    l.field("Your own accent", "A code such as #0a84ff", Field::Accent, "#rrggbb");
}

/// The colour of the bar, the Dock and the panels.
fn glass_colour(l: &mut List) {
    let st = l.ui.st;
    let look = &st.cfg.look;
    let mut all = vec![("", "A", "From the wallpaper", st.accent), ("accent", "=", "Same as the accent", st.pal.accent), ("none", "–", "No colour", smooth_core::color::rgb(0x3a3a40))];
    all.extend(COLOURS.map(|h| (h, "", h, Color::parse(h).unwrap_or(st.accent))));
    swatches(l, "Bar colour", "A: follows the wallpaper", &look.glass_colour, &all, |c, v| c.look.glass_colour = v);
    l.field("Your own bar colour", "A code such as #1e3a8a", Field::GlassColour, "#rrggbb");
    if look.glass_colour != "none" {
        percent_slider(l, "Amount of colour", super::bar::percent(look.colour_amount), look.colour_amount, Slide::Colour);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
