//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// `Spread`: what comes before the pill is on the left of the screen, what comes after it on the right.
    Arrange { Spread, Together }
);
choice!(
    /// `Liquid`: clear, with light in its edges, and bending what is behind.
    Finish { Frosted, Liquid }
);
choice!(
    /// What Mac mode puts on a screen.
    Part { TopBar, Dock, DynamicIsland, Load, Speed, Music, TrayIcons, Sky, Loudness, Spotlight }
);
/// Anything that can be on one screen and not on another. No two have the same name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Thing {
    Island(Island),
    Part(Part),
}
impl Thing {
    /// One of the screens has to have it.
    fn needed(self) -> bool {
        match self {
            Thing::Island(i) => i.fixed(),
            Thing::Part(p) => matches!(p, Part::TopBar | Part::Dock | Part::DynamicIsland),
        }
    }
}
choice!(
    /// What Control Centre can hold: first the wide ones, then the small ones.
    Tile { Wifi, Ethernet, Bluetooth, Sound, Power, Speed, Quiet, Focus, Dark, Music, Screenshot, Record, Phone, Picker, NightLight, Cast, Accessibility, Clipboard, Wallpaper, Displays }
);
impl Tile {
    pub fn wide(self) -> bool {
        self as u8 <= Tile::Speed as u8
    }
}
choice!(
    /// Part of the screen an island is in.
    Zone { Left, Middle, Right }
);
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// How large the pill gets for a notification.
    NoteSize { Normal, Compact, Large }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    /// The strip along the top in Mac mode. Never part of the user's own order.
    MenuBar,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::MenuBar,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::MenuBar)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub tools: Tools,
    pub look: Look,
    pub bar: Bar,
    pub mac: Mac,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    /// Names of the screens that are left to Windows and its taskbar.
    pub off_displays: Vec<String>,
    /// What a screen, by its name, does not have.
    pub without: BTreeMap<String, Vec<Thing>>,
    /// Id of the app that records the screen; empty for Smooth itself, `windows` for what Windows has.
    pub recorder: String,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

/// Screenshots, recordings, and the phone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    /// Empty: a part of the screen, with what Windows has. `screen`: all of it, with the bar. Otherwise the id of an app.
    pub screenshot: String,
    /// The shortcut that app listens to, such as `Ctrl+Shift+4`. Without one the app is only opened.
    pub screenshot_keys: String,
    /// The same for an app that records.
    pub record_start: String,
    pub record_pause: String,
    pub record_save: String,
    /// What Smooth records itself, besides the picture.
    pub record_sound: bool,
    pub record_microphone: bool,
    /// 60 pictures a second instead of 30.
    pub record_60: bool,
    /// Listen to the notifications and calls of a paired iPhone.
    pub phone: bool,
    /// Id of the app that shows the screen of the phone; empty for the first one that is installed.
    pub mirror: String,
}
impl Tools {
    /// The whole screen instead of an app.
    pub const SCREEN: &'static str = "screen";
    /// What Windows has.
    pub const WINDOWS: &'static str = "windows";
}
impl Default for Tools {
    fn default() -> Self {
        let no = String::new;
        Self {
            screenshot: no(),
            screenshot_keys: no(),
            record_start: no(),
            record_pause: no(),
            record_save: no(),
            record_sound: true,
            record_microphone: false,
            record_60: false,
            phone: false,
            mirror: no(),
        }
    }
}
/// How many times tiles were added to Control Centre.
const TILES: u8 = 1;
fn none() -> u8 {
    0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    pub finish: Finish,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    /// What the glass of the bar and the panels is coloured with: empty for the wallpaper, `accent`, `none`, or `#rrggbb`.
    pub glass_colour: String,
    /// How much of that colour, 0 – 1.
    pub colour_amount: f32,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    /// The whole bar takes the colour of the album cover while music plays, not only the pill.
    pub music_bar: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub arrange: Arrange,
    /// Where islands were put. The others are left of the middle if they come before the pill, and right of it after it.
    pub zones: BTreeMap<Island, Zone>,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                self.add(Island::Tray);
            }
        }
    }
    pub fn zone(&self, i: Island) -> Zone {
        let at = |i: Island| self.order.iter().position(|o| *o == i);
        self.zones.get(&i).copied().unwrap_or(match at(i).cmp(&at(Island::Pill)) {
            _ if i == Island::Pill => Zone::Middle,
            std::cmp::Ordering::Less => Zone::Left,
            _ => Zone::Right,
        })
    }
    /// Everything gets a place of its own, so that moving one island, or the pill, does not move others.
    pub fn put(&mut self, i: Island, z: Zone) {
        self.zones = self.order.iter().map(|o| (*o, self.zone(*o))).collect();
        self.zones.insert(i, z);
    }
    /// One step along the bar, past the next one in the same part of the screen.
    pub fn nudge(&mut self, i: Island, right: bool) {
        let z = self.zone(i);
        let same: Vec<usize> = (0..self.order.len()).filter(|k| self.zone(self.order[*k]) == z).collect();
        let Some(at) = same.iter().position(|k| self.order[*k] == i) else { return };
        let to = if right { at + 1 } else { at.wrapping_sub(1) };
        if let Some(to) = same.get(to) {
            // What is not said yet depends on the order.
            self.put(i, z);
            self.order.swap(same[at], *to);
        }
    }
    /// Next to the clock, which keeps its corner.
    pub fn add(&mut self, i: Island) {
        let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
        self.order.insert(at, i);
    }
    /// The order of a version that had everything in the middle, for the sides of the screen: apps on the left,
    /// numbers on the right, the clock at the very end.
    fn spread(&mut self) {
        use Island::*;
        let had = std::mem::take(&mut self.order);
        let rest = had.iter().copied().filter(|i| !matches!(i, Apps | Ai | Pill | Network | Tray | Status));
        let ai = had.iter().copied().filter(|i| *i == Ai);
        let tray = had.iter().copied().filter(|i| *i == Tray);
        self.order = [Apps].into_iter().chain(ai).chain([Pill]).chain(rest).chain([Network]).chain(tray).chain([Status]).collect();
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

/// A menu bar along the top and a Dock at the bottom of every screen. While it is on, it takes the place of the
/// islands; their own settings are kept for when it is switched off again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mac {
    pub on: bool,
    /// Size of the icons in the Dock.
    pub dock_size: f32,
    /// How many times larger the icon under the pointer gets.
    pub dock_zoom: f32,
    pub launchpad: bool,
    pub settings: bool,
    /// The iPhone, with its notifications and calls.
    pub phone: bool,
    pub downloads: bool,
    pub trash: bool,
    /// The icons of apps in the background are in Control Centre too, not only in the menu bar.
    pub centre_tray: bool,
    /// Dots under the apps that are open.
    pub dots: bool,
    /// Names of menus next to the name of the app.
    pub menus: bool,
    pub show_weather: bool,
    pub show_load: bool,
    /// How fast things come and go over the network.
    pub show_speed: bool,
    /// The menu bar stays while the Dock hides.
    pub keep_menu: bool,
    pub show_music: bool,
    pub show_tray: bool,
    pub show_volume: bool,
    pub show_percent: bool,
    pub show_search: bool,
    pub show_date: bool,
}
impl Mac {
    pub const DOCK_MIN: f32 = 32.0;
    pub const DOCK_MAX: f32 = 72.0;
    pub const ZOOM_MAX: f32 = 2.0;
}
impl Default for Mac {
    fn default() -> Self {
        Self {
            on: false,
            dock_size: 48.0,
            dock_zoom: 1.5,
            launchpad: true,
            settings: true,
            phone: true,
            downloads: true,
            centre_tray: false,
            trash: true,
            dots: true,
            menus: true,
            show_weather: true,
            show_load: false,
            show_speed: true,
            keep_menu: true,
            show_music: true,
            show_tray: true,
            show_volume: true,
            show_percent: true,
            show_search: true,
            show_date: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    /// What Control Centre shows, in this order.
    pub tiles: Vec<Tile>,
    /// Up to which addition of tiles this list has been looked over, so that new ones come once to those who have a list already.
    #[serde(default = "none")]
    pub tiles_known: u8,
    /// What plays, in Control Centre.
    pub now_playing: bool,
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    pub size: NoteSize,
    /// What else the pill tells.
    pub timer: bool,
    pub music: bool,
    pub copied: bool,
    pub copied_seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// Tell each time this many per cent more are used up; 0 for never.
    pub steps: u32,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            off_displays: vec![],
            without: BTreeMap::new(),
            recorder: String::new(),
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            // This is a build of one's own: the official program would take its place, without Mac mode.
            updates: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            finish: Finish::Frosted,
            tint: 0.62,
            accent: String::new(),
            glass_colour: String::new(),
            colour_amount: 0.5,
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            music_bar: false,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            arrange: Arrange::Spread,
            zones: BTreeMap::new(),
            order: vec![Apps, Ai, Pill, Disk, Memory, Cpu, Network, Status],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { tiles: Tile::ALL.to_vec(), tiles_known: TILES, now_playing: true, media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            in_pill: true,
            codes: true,
            seconds: 6,
            agents: Agents::Off,
            shots: true,
            muted: vec![],
            size: NoteSize::Normal,
            timer: true,
            music: true,
            copied: true,
            copied_seconds: 3,
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, steps: 25, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            tools: section(&t, "tools"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            mac: section(&t, "mac"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        if t.get("bar").and_then(|b| b.as_table()).is_some_and(|b| b.contains_key("order") && !b.contains_key("arrange")) {
            c.bar.spread();
        }
        c.repair();
        c
    }
    /// The edge of the screen an island belongs to.
    pub fn edge_of(&self, i: Island) -> Edge {
        match (self.mac.on, i) {
            (false, _) => self.bar.edge,
            (true, Island::Apps) => Edge::Bottom,
            (true, _) => Edge::Top,
        }
    }
    /// Do panels open beside the bar instead of growing out of it?
    pub fn floats(&self) -> bool {
        self.mac.on || self.bar.floating_panels
    }
    pub fn icon_size(&self) -> f32 {
        if self.mac.on {
            self.mac.dock_size
        } else {
            self.bar.icon_size
        }
    }
    /// How much an icon grows right under the pointer.
    pub fn zoom(&self) -> f32 {
        if self.mac.on {
            self.mac.dock_zoom
        } else {
            1.4
        }
    }
    pub fn on_every_screen(&self) -> bool {
        self.mac.on || self.bar.all_screens
    }
    /// Is Smooth on this screen? Elsewhere the taskbar of Windows stays.
    pub fn on_display(&self, name: &str, primary: bool) -> bool {
        if self.on_every_screen() {
            !self.general.off_displays.iter().any(|d| d == name)
        } else {
            primary
        }
    }
    /// Show a tile of Control Centre, or do not.
    pub fn switch_tile(&mut self, t: Tile) {
        if self.home.tiles.contains(&t) {
            self.home.tiles.retain(|x| *x != t);
        } else {
            self.home.tiles.push(t);
        }
    }
    /// Past the next one of the same size.
    pub fn move_tile(&mut self, t: Tile, right: bool) {
        let v = &mut self.home.tiles;
        let same: Vec<usize> = (0..v.len()).filter(|i| v[*i].wide() == t.wide()).collect();
        let Some(at) = same.iter().position(|i| v[*i] == t) else { return };
        let to = if right { at + 1 } else { at.wrapping_sub(1) };
        if let Some(to) = same.get(to) {
            v.swap(same[at], *to);
        }
    }
    /// Is this wanted on any screen at all?
    fn wanted(&self, t: Thing) -> bool {
        let m = &self.mac;
        match t {
            Thing::Island(i) => self.bar.order.contains(&i),
            Thing::Part(p) => match p {
                Part::TopBar | Part::Dock | Part::DynamicIsland => true,
                Part::Load => m.show_load,
                Part::Speed => m.show_speed,
                Part::Music => m.show_music,
                Part::TrayIcons => m.show_tray,
                Part::Sky => m.show_weather,
                Part::Loudness => m.show_volume,
                Part::Spotlight => m.show_search,
            },
        }
    }
    fn want(&mut self, t: Thing, on: bool) {
        let m = &mut self.mac;
        match t {
            Thing::Island(i) if !on => self.bar.order.retain(|x| *x != i),
            Thing::Island(i) if !self.bar.order.contains(&i) => self.bar.add(i),
            Thing::Part(Part::Load) => m.show_load = on,
            Thing::Part(Part::Speed) => m.show_speed = on,
            Thing::Part(Part::Music) => m.show_music = on,
            Thing::Part(Part::TrayIcons) => m.show_tray = on,
            Thing::Part(Part::Sky) => m.show_weather = on,
            Thing::Part(Part::Loudness) => m.show_volume = on,
            Thing::Part(Part::Spotlight) => m.show_search = on,
            _ => {}
        }
    }
    /// Is this on the screen `name`? `all`: the connected screens Smooth is on.
    pub fn shows<'a>(&self, name: &str, mut all: impl Iterator<Item = &'a str>, t: Thing) -> bool {
        let hides = |d: &str| self.general.without.get(d).is_some_and(|v| v.contains(&t));
        // The screen that has the only Dock may have been unplugged.
        self.wanted(t) && (!hides(name) || t.needed() && all.all(hides))
    }
    /// Put something on one screen, or take it from there. What has to be somewhere stays on the last one.
    pub fn switch_on(&mut self, all: &[String], name: &str, t: Thing) {
        let shown = |c: &Config, d: &str| c.shows(d, all.iter().map(String::as_str), t);
        let mut on: Vec<String> = all.iter().filter(|d| shown(self, d)).cloned().collect();
        if !on.iter().any(|d| d == name) {
            on.push(name.into());
        } else if on.len() > 1 || !t.needed() {
            on.retain(|d| d != name);
        } else {
            return;
        }
        self.want(t, !on.is_empty());
        for d in all {
            let v = self.general.without.entry(d.clone()).or_default();
            v.retain(|x| *x != t);
            // What is off everywhere comes back everywhere.
            if !on.is_empty() && !on.contains(d) {
                v.push(t);
            }
        }
        self.general.without.retain(|_, v| !v.is_empty());
    }
    /// Switch one of the connected screens (name, main one) on or off. The last one stays on.
    pub fn switch_display(&mut self, all: &[(String, bool)], name: &str) {
        let mut off: Vec<String> = all.iter().filter(|d| !self.on_display(&d.0, d.1)).map(|d| d.0.clone()).collect();
        if off.iter().any(|d| d == name) {
            off.retain(|d| d != name);
        } else if off.len() + 1 < all.len() {
            off.push(name.into());
        } else {
            return;
        }
        // Not connected now, but remembered.
        off.extend(self.general.off_displays.iter().filter(|d| !all.iter().any(|a| a.0 == **d)).cloned());
        self.general.off_displays = off;
        self.bar.all_screens = true;
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        if self.home.tiles_known < TILES {
            self.home.tiles.extend([Tile::Music, Tile::Phone]);
            self.home.tiles_known = TILES;
        }
        let mut tiles = vec![];
        self.home.tiles.retain(|t| {
            !tiles.contains(t) && {
                tiles.push(*t);
                true
            }
        });
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| *i != Island::MenuBar && seen.insert(*i));
        let within = |v: f32, a: f32, b: f32, or: f32| if v.is_finite() { v.clamp(a, b) } else { or };
        self.mac.dock_size = within(self.mac.dock_size, Mac::DOCK_MIN, Mac::DOCK_MAX, 48.0).round();
        self.mac.dock_zoom = within(self.mac.dock_zoom, 1.0, Mac::ZOOM_MAX, 1.5);
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, usize::MAX), (Island::Apps, 0)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.look.colour_amount = within(self.look.colour_amount, 0.0, 1.0, 0.5);
        if !matches!(self.look.glass_colour.as_str(), "" | "accent" | "none") && Color::parse(&self.look.glass_colour).is_none() {
            self.look.glass_colour.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(1, 60);
        self.alerts.copied_seconds = self.alerts.copied_seconds.clamp(1, 10);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn a_screen_can_be_left_to_windows() {
        let all = [("A".to_string(), true), ("B".to_string(), false)];
        let on = |c: &Config| all.iter().map(|d| c.on_display(&d.0, d.1)).collect::<Vec<_>>();
        let mut c = Config::default();
        c.general.off_displays = vec!["Unplugged".into()];
        assert_eq!(on(&c), [true, true]);
        c.switch_display(&all, "A");
        assert_eq!(on(&c), [false, true]);
        c.switch_display(&all, "B");
        assert_eq!(on(&c), [false, true], "the last one stays");
        c.mac.on = true;
        assert_eq!(on(&c), [false, true], "the same in Mac mode");
        c.switch_display(&all, "A");
        assert_eq!(on(&c), [true, true]);
        assert_eq!(c.general.off_displays, ["Unplugged"]);
        // From the setting of older versions: only the main one.
        let mut c = Config::parse("[bar]\nall_screens = false\n");
        assert_eq!(on(&c), [true, false]);
        c.switch_display(&all, "B");
        assert_eq!(on(&c), [true, true]);
    }

    #[test]
    fn an_older_order_goes_to_the_sides_once() {
        use Island::*;
        let mut c = Config::parse("[bar]\norder = [\"disk\", \"memory\", \"cpu\", \"tray\", \"status\", \"pill\", \"apps\", \"ai\"]");
        assert_eq!(c.bar.order, [Apps, Ai, Pill, Disk, Memory, Cpu, Network, Tray, Status]);
        // What is moved afterwards stays where it was put.
        c.bar.order.swap(0, 8);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn new_tiles_come_once_to_a_list_of_ones_own() {
        let mut c: Config = toml::from_str("[home]\ntiles = [\"wifi\", \"dark\"]").unwrap();
        c.repair();
        assert_eq!(c.home.tiles, [Tile::Wifi, Tile::Dark, Tile::Music, Tile::Phone]);
        c.switch_tile(Tile::Phone);
        c.repair();
        assert!(!c.home.tiles.contains(&Tile::Phone), "and stay away when they are switched off");
    }
    #[test]
    fn tiles_and_the_dock_can_be_chosen() {
        let mut c = Config::default();
        c.switch_tile(Tile::Cast);
        assert!(!c.home.tiles.contains(&Tile::Cast));
        c.switch_tile(Tile::Cast);
        assert_eq!(c.home.tiles.last(), Some(&Tile::Cast));
        c.move_tile(Tile::Quiet, false);
        assert_eq!(c.home.tiles.iter().find(|t| !t.wide()), Some(&Tile::Quiet), "small ones stay behind the wide ones");
        c.move_tile(Tile::Wifi, true);
        assert_eq!(c.home.tiles[..2], [Tile::Ethernet, Tile::Wifi]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        assert_eq!(Config::parse("[general]\nwithout = { A = ['dock', 'disk', 'tray-icons'] }").general.without["A"].len(), 3);
    }
    #[test]
    fn each_screen_has_its_own_things() {
        let mut c = Config::default();
        let all = ["A".to_string(), "B".to_string()];
        let on = |c: &Config, t| ["A", "B"].map(|n| c.shows(n, ["A", "B"].into_iter(), t));
        let dock = Thing::Part(Part::Dock);
        c.switch_on(&all, "A", dock);
        assert_eq!(on(&c, dock), [false, true]);
        assert!(c.shows("A", ["A"].into_iter(), dock), "the other screen is gone");
        c.switch_on(&all, "B", dock);
        assert_eq!(on(&c, dock), [false, true], "it has to be somewhere");
        c.switch_on(&all, "A", dock);
        assert!(c.general.without.is_empty() && on(&c, dock) == [true, true]);
        // Off everywhere, then only on one.
        for t in [Thing::Part(Part::Load), Thing::Island(Island::Disk)] {
            c.want(t, false);
            c.switch_on(&all, "B", t);
            assert_eq!((on(&c, t), c.wanted(t)), ([false, true], true));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            c.switch_on(&all, "B", t);
            assert_eq!((on(&c, t), c.wanted(t)), ([false, false], false));
            assert!(c.general.without.is_empty());
        }
    }

    #[test]
    fn islands_go_where_they_are_put() {
        use Island::*;
        let mut c = Config::default();
        assert_eq!((c.bar.zone(Apps), c.bar.zone(Pill), c.bar.zone(Status)), (Zone::Left, Zone::Middle, Zone::Right));
        c.bar.put(Pill, Zone::Right);
        assert_eq!((c.bar.zone(Pill), c.bar.zone(Apps), c.bar.zone(Memory)), (Zone::Right, Zone::Left, Zone::Right));
        c.bar.put(Cpu, Zone::Left);
        c.bar.nudge(Cpu, false);
        let left = |c: &Config| c.bar.order.iter().copied().filter(|i| c.bar.zone(*i) == Zone::Left).collect::<Vec<_>>();
        assert_eq!(left(&c), [Apps, Cpu, Ai]);
        c.bar.nudge(Apps, false);
        assert_eq!(left(&c), [Apps, Cpu, Ai], "nothing before the first");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn colours_of_the_glass() {
        let of = |v: &str| Config::parse(&format!("[look]\nglass_colour = \"{v}\"\ncolour_amount = 7.0\n")).look;
        assert_eq!((of("none").glass_colour.as_str(), of("#0a84ff").glass_colour.as_str(), of("purple").glass_colour.as_str()), ("none", "#0a84ff", ""));
        assert_eq!(of("").colour_amount, 1.0);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\narrange = \"together\"\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn mac_mode_leaves_the_other_settings_alone() {
        let mut c = Config::parse("[bar]\nedge = \"top\"\nall_screens = false\norder = [\"menu-bar\", \"status\"]\n[mac]\ndock_size = 500.0\ndock_zoom = 0.1\n");
        assert!(!c.mac.on && !c.bar.order.contains(&Island::MenuBar));
        assert_eq!((c.mac.dock_size, c.mac.dock_zoom), (Mac::DOCK_MAX, 1.0));
        let before = c.bar.clone();
        assert_eq!((c.edge_of(Island::Apps), c.floats(), c.on_every_screen()), (Edge::Top, false, false));
        c.mac.on = true;
        assert_eq!((c.edge_of(Island::Apps), c.edge_of(Island::MenuBar)), (Edge::Bottom, Edge::Top));
        assert!(c.floats() && c.on_every_screen());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        assert_eq!(c.bar, before);
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 1));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
