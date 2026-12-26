//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
    /// The keys that do the same.
    keys: &'static str,
}
/// Is this program (its file, without `.exe`) a browser? They all know the same shortcuts.
pub fn browser(exe: &str) -> bool {
    ["chrome", "msedge", "brave", "opera", "vivaldi", "chromium", "firefox", "librewolf", "zen", "waterfox", "thorium"].contains(&exe)
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, keys: "" });
    let front = st.active;
    let key = |glyph, label: &str, keys: &'static str| Some(Item { glyph, label: label.into(), act: Act::Press(front, keys), bad: false, keys });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, keys: "" });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false, keys: "" };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Shots => {
            let set = |s: &str| Act::Shoot(Some(s.into()));
            let mut v = vec![i(g::PICTURE, "A part of the screen", set("")), i(g::SCREEN, "This whole screen, with the bar", set(smooth_core::config::Tools::SCREEN))];
            v.extend(st.shooters().into_iter().map(|a| i(g::CAMERA, &a.name, set(&a.id))));
            v.extend([None, i(g::SETTINGS, "Choose the default…", Act::Open(What::Settings(Page::Home)))]);
            v
        }
        Menu::Record => {
            let one = st.displays.len() < 2;
            let mut v: Vec<_> = st
                .displays
                .iter()
                .enumerate()
                .map(|(n, m)| {
                    let name = if one { "This screen".to_string() } else { format!("Screen {}{}", n + 1, if m.primary { " (main)" } else { "" }) };
                    i(g::RECORD, &format!("{name} · {}×{}", m.w, m.h), Act::RecordScreen(m.id))
                })
                .collect();
            v.extend([None, i(g::SETTINGS, "Sound, microphone, other apps…", Act::Open(What::Settings(Page::Home)))]);
            v
        }
        Menu::Mark => vec![
            i(g::INFO, "About This PC", Act::Url("ms-settings:about".into())),
            None,
            i(g::SETTINGS, "System Settings…", Act::Open(What::Settings(Page::General))),
            i(g::DOWNLOAD, "App Store…", Act::Url("ms-windows-store:".into())),
            None,
            i(g::STOP, "Force Quit…", Act::Url("taskmgr.exe".into())),
            None,
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::RESTART, "Restart…", Act::Session(Session::Restart)),
            i(g::POWER, "Shut Down…", Act::Session(Session::ShutDown)),
            None,
            i(g::LOCK, "Lock Screen", Act::Session(Session::Lock)),
            i(g::SIGN_OUT, "Log Out…", Act::Session(Session::SignOut)),
            None,
            i(g::CLOSE, "Quit Smooth", Act::Quit),
        ],
        Menu::Front(id) => {
            let exe = st.front_exe();
            let mut v = vec![];
            if browser(&exe) {
                let mozilla = ["firefox", "librewolf", "zen", "waterfox"].contains(&exe.as_str());
                let page = |chrome, firefox| Act::Address(front, if mozilla { firefox } else { chrome });
                v.extend([
                    key(g::ADD, "New Tab", "Ctrl+T"),
                    i(g::SETTINGS, "Settings…", page("chrome://settings", "about:preferences")),
                    key(g::DOWNLOAD, "Downloads", if exe == "firefox" { "Ctrl+Shift+Y" } else { "Ctrl+J" }),
                    i(g::APPS, "Extensions", page("chrome://extensions", "about:addons")),
                    None,
                ]);
            } else if ["code", "cursor", "discord", "slack", "windowsterminal", "obsidian", "spotify", "claude"].contains(&exe.as_str()) {
                v.extend([key(g::SETTINGS, "Settings…", "Ctrl+Comma"), None]);
            }
            v.extend(items(st, monitor, &Menu::App(id.clone())));
            v
        }
        Menu::Doc => {
            let exe = st.front_exe();
            let (web, files) = (browser(&exe), exe == "explorer");
            let mut v = vec![];
            if web || files || exe == "notepad" || exe == "windowsterminal" {
                v.push(key(g::ADD, "New Tab", if exe == "windowsterminal" { "Ctrl+Shift+T" } else { "Ctrl+T" }));
            }
            v.push(key(g::WINDOW, if web || files { "New Window" } else { "New" }, "Ctrl+N"));
            if web {
                v.push(key(g::HIDE, "New Private Window", if ["firefox", "librewolf", "zen", "waterfox"].contains(&exe.as_str()) { "Ctrl+Shift+P" } else { "Ctrl+Shift+N" }));
            }
            if files {
                v.push(key(g::FOLDER, "New Folder", "Ctrl+Shift+N"));
            } else {
                v.extend([key(g::FOLDER, "Open…", "Ctrl+O"), None, key(g::DOWNLOAD, "Save…", "Ctrl+S"), key(g::FILE, "Print…", "Ctrl+P")]);
            }
            v.push(None);
            if web || files {
                v.push(key(g::CLOSE, "Close Tab", "Ctrl+W"));
            }
            v.push(key(g::CLOSE, "Close Window", "Alt+F4"));
            v
        }
        Menu::Edit => vec![
            key(NONE, "Undo", "Ctrl+Z"),
            key(NONE, "Redo", "Ctrl+Y"),
            None,
            key(NONE, "Cut", "Ctrl+X"),
            key(g::COPY, "Copy", "Ctrl+C"),
            key(g::PASTE, "Paste", "Ctrl+V"),
            key(NONE, "Select All", "Ctrl+A"),
            None,
            key(g::SEARCH, "Find…", "Ctrl+F"),
        ],
        Menu::History => vec![
            key(g::BACK, "Back", "Alt+Left"),
            key(g::RIGHT, "Forward", "Alt+Right"),
            key(g::REFRESH, "Reload This Page", "Ctrl+R"),
            None,
            key(g::RESTART, "Reopen Closed Tab", "Ctrl+Shift+T"),
            key(g::CLOCK, "Show Full History", "Ctrl+H"),
        ],
        Menu::Bookmarks => vec![key(g::ADD, "Bookmark This Page…", "Ctrl+D"), key(g::STASH, "Show All Bookmarks", "Ctrl+Shift+O")],
        Menu::Go => {
            let to = |glyph, name, place: &str| i(glyph, name, Act::Url(format!("shell:{place}")));
            vec![
                to(g::STASH, "Recents", "Recent"),
                to(g::FILE, "Documents", "Personal"),
                to(g::SCREEN, "Desktop", "Desktop"),
                to(g::DOWNLOAD, "Downloads", "Downloads"),
                to(g::PICTURE, "Pictures", "My Pictures"),
                to(g::HOME, "Home", "Profile"),
                None,
                to(g::MEMORY, "Computer", "MyComputerFolder"),
                to(g::GLOBE, "Network", "NetworkPlacesFolder"),
                i(g::APPS, "Applications", Act::Open(What::Start)),
                to(g::DELETE, "Trash", "RecycleBinFolder"),
            ]
        }
        Menu::View => {
            let flip = |on: bool, name, f: fn(&mut smooth_core::config::Config)| i(if on { g::CHECK } else { NONE }, name, Act::Set(std::rc::Rc::new(f)));
            use smooth_core::config::Hide;
            vec![
                key(g::ADD, "Zoom In", "Ctrl+Plus"),
                key(NONE, "Zoom Out", "Ctrl+Minus"),
                key(NONE, "Actual Size", "Ctrl+0"),
                key(g::SCREEN, "Full Screen", "F11"),
                None,
                i(g::SCREEN, tr("Show desktop"), Act::ShowDesktop),
                i(g::STASH, tr("Clipboard"), Act::Open(What::Clips)),
                i(g::BELL, "Notification Centre", Act::Open(What::Home)),
                None,
                flip(st.cfg.bar.magnify, "Dock Magnification", |c| c.bar.magnify ^= true),
                flip(st.cfg.bar.hide == Hide::Always, "Hide Dock and Menu Bar", |c| c.bar.hide = if c.bar.hide == Hide::Always { Hide::Never } else { Hide::Always }),
                flip(st.cfg.mac.show_load, "Processor and Memory", |c| c.mac.show_load ^= true),
                None,
                i(g::BRUSH, "Desktop & Dock Settings…", Act::Open(What::Settings(Page::Mac))),
            ]
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

fn shown(keys: &str) -> String {
    keys.replace("Comma", ",").replace("Plus", "+").replace("Minus", "−").replace("Left", "←").replace("Right", "→")
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let keys = v.iter().flatten().filter(|i| !i.keys.is_empty()).map(|i| sh.measure(&shown(i.keys), 12.0, 400, None).0 + 26.0).fold(0.0, f32::max);
    let w = w.fold(120.0, f32::max).min(320.0) + keys;
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        if !i.keys.is_empty() {
            let keys = shown(i.keys);
            let w = ui.p.measure(&keys, 12.0, 400) + 4.0;
            ui.right(&keys, q.cut_right(w), 12.0, 400, c.faint);
        }
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
