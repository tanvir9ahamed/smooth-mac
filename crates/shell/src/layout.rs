//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Arrange, Edge, Island, Part, Thing, Zone};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    if st.cfg.mac.on {
        return desktop(st, sh, ctx);
    }
    let order = &st.cfg.bar.order;
    // A panel needs the island it grows out of.
    let shown = |i: Island| grown.is_some_and(|g| g.0 == i) || st.shows(ctx.monitor, Thing::Island(i));
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().filter(|i| shown(**i)).map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let spread = st.cfg.bar.arrange == Arrange::Spread;
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop && !spread).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, GAP);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, GAP);
        }
        room
    });
    if spread {
        placed = sides(items, |i| st.cfg.bar.zone(i), ctx.w, grown.map(|(i, s)| (i, s.0)));
    } else if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// One group starts at the left edge, one ends at the right one, and one is in the middle as long as they leave it there. `grown`: an island that is as wide as its panel now.
fn sides(mut items: Vec<Item<Island>>, zone: impl Fn(Island) -> Zone, w: f32, grown: Option<(Island, f32)>) -> Vec<Placed<Island>> {
    if let Some((i, wide)) = grown {
        items.iter_mut().filter(|x| x.kind == i).for_each(|x| x.w = wide);
        // Whatever finds no room next to a panel leaves: the widgets first, the pill last.
        while items.iter().map(|i| i.w + GAP).sum::<f32>() - GAP > w - 2.0 * MARGIN {
            let worth = |k: Island| match k {
                Island::Pill => 3,
                Island::Status => 2,
                Island::Apps => 1,
                _ => 0,
            };
            let Some(out) = items.iter().map(|x| x.kind).filter(|k| *k != i).min_by_key(|k| worth(*k)) else { break };
            items.retain(|x| x.kind != out);
        }
    }
    let of = |z: Zone| items.iter().filter(|i| zone(i.kind) == z).map(|i| (i.kind, i.w)).collect::<Vec<_>>();
    let wide = |v: &[(Island, f32)]| v.iter().map(|i| i.1 + GAP).sum::<f32>();
    let (left, middle, right) = (of(Zone::Left), of(Zone::Middle), of(Zone::Right));
    let end = (w - MARGIN).floor() - (wide(&right) - GAP).max(0.0).ceil();
    let half = wide(&middle) - GAP;
    let start = ((w - half) / 2.0).round().min(end - if right.is_empty() { 0.0 } else { GAP } - half).max(MARGIN + wide(&left));
    let mut placed = vec![];
    for (group, from) in [(left, MARGIN), (middle, start), (right, end)] {
        let mut x = from;
        for (kind, w) in group {
            placed.push(Placed { kind, x, w });
            x += w + GAP;
        }
    }
    placed
}

/// Mac mode: the menu bar, the Dock, and the pill in the middle below it while it has something to say.
fn desktop(st: &State, sh: &Shared, ctx: &mut Ctx) -> Vec<(Island, Rect)> {
    let slot = bar::slot(st);
    let room = ctx.w - 2.0 * MARGIN - bar::dock_extras(st) - DOCK_PAD;
    ctx.apps = fit_apps(st.tasks_on(ctx.monitor).len(), slot, 0.0, room);
    let (w, h) = bar::size(st, sh, *ctx, Island::Apps);
    let mut v = vec![];
    if st.has(ctx.monitor, Part::TopBar) {
        v.push((Island::MenuBar, rect(0.0, 0.0, ctx.w, MENU_H)));
    }
    if st.has(ctx.monitor, Part::Dock) {
        v.push((Island::Apps, rect(((ctx.w - w) / 2.0).round(), ctx.h - DOCK_GAP - h, w, h)));
    }
    if bar::speaks(st) && st.has(ctx.monitor, Part::DynamicIsland) {
        let (w, h) = bar::size(st, sh, *ctx, Island::Pill);
        v.push((Island::Pill, rect(((ctx.w - w) / 2.0).round(), MENU_H + 6.0, w, h)));
    }
    v
}
/// Height of the menu bar, and the space around and in the Dock.
pub const MENU_H: f32 = 30.0;
pub const DOCK_GAP: f32 = 6.0;
pub const DOCK_PAD: f32 = 40.0;
/// How much of the screen is kept free at the top and at the bottom.
pub fn strips(st: &State, monitor: isize) -> (f32, f32) {
    match st.cfg.bar.edge {
        _ if st.cfg.mac.on => {
            let part = |p, h| if st.has(monitor, p) { h } else { 0.0 };
            (part(Part::TopBar, MENU_H), part(Part::Dock, bar::dock_height(st) + 2.0 * DOCK_GAP))
        }
        Edge::Top => (STRIP, 0.0),
        Edge::Bottom => (0.0, STRIP),
    }
}
/// Whether what belongs to a place at this height opens upwards.
pub fn upwards(st: &State, ctx: Ctx, y: f32) -> bool {
    if st.cfg.mac.on {
        y > ctx.h / 2.0
    } else {
        st.cfg.bar.edge == Edge::Bottom
    }
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let up = upwards(st, ctx, from.cy());
    let inset = match st.cfg.mac.on {
        true if up => strips(st, ctx.monitor).1 + gap,
        true => MENU_H + 8.0,
        false => MARGIN + bar::pill_height(st) + gap,
    };
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if up { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let (up, mac) = (upwards(st, ctx, from.cy()), st.cfg.mac.on);
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = match up {
        // The Dock is as high as its icons, and what grows there reaches above it.
        true if mac => {
            let grown = if st.cfg.bar.magnify { (st.cfg.icon_size() * (st.cfg.zoom() - 1.0) - 8.0).max(0.0) } else { 0.0 };
            ctx.h - strips(st, ctx.monitor).1 + DOCK_GAP - grown - gap - s.1
        }
        true => from.y.min(bottom + 3.0) - gap - s.1,
        false if mac => from.bottom().max(MENU_H) + gap.min(6.0),
        false => from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap,
    };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = upwards(st, ctx, y);
    let (above_us, below) = strips(st, ctx.monitor);
    if if bottom { y > ctx.h - below } else { y < above_us } {
        // A menu of the menu bar hangs from its name, not around the pointer.
        let x = if st.cfg.mac.on && !bottom { x + s.0 / 2.0 - 16.0 } else { x };
        return above(st, ctx, rect(x, if bottom { ctx.h - below } else { above_us }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn apps_go_left_and_the_clock_to_the_right_corner() {
        let sh = shared();
        for w in [2560.0, 1920.0, 1366.0, 1080.0] {
            let (mut ctx, st) = screen(w, 900.0);
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!((v[0].0, v[0].1.x), (Island::Apps, MARGIN));
            let last = v[v.len() - 1];
            assert_eq!(last.0, Island::Status);
            assert!((w - MARGIN - 1.0..=w - MARGIN).contains(&last.1.right()));
            assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.01), "nothing overlaps on {w}: {v:?}");
            if w > 1900.0 {
                let pill = v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
                assert!((pill.cx() - w / 2.0).abs() <= 1.0);
                assert!([Island::Memory, Island::Network].iter().all(|k| v.iter().any(|i| i.0 == *k && i.1.x > w / 2.0)));
            }
            // Whatever is put wherever, nothing overlaps or leaves the screen.
            for (i, z) in [(Island::Pill, Zone::Right), (Island::Status, Zone::Left), (Island::Apps, Zone::Middle), (Island::Apps, Zone::Right)] {
                let (mut ctx, mut st) = screen(w, 900.0);
                st.cfg.bar.put(i, z);
                let v = islands(&st, &sh, &mut ctx, None);
                assert!(v.iter().any(|x| x.0 == i) && v[0].1.x >= MARGIN - 0.01 && v[v.len() - 1].1.right() <= w - MARGIN + 0.01);
                assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.01), "{i:?} {z:?} on {w}: {v:?}");
            }
            for i in [Island::Apps, Island::Pill, Island::Status] {
                let v = islands(&st, &sh, &mut ctx, Some((i, (640.0, 500.0))));
                assert!(v.iter().any(|x| x.0 == i && x.1.w == 640.0));
                assert!(v[0].1.x >= MARGIN - 0.01 && v[v.len() - 1].1.right() <= w - MARGIN + 0.01);
                assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.01), "{i:?} on {w}: {v:?}");
            }
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        st.cfg.bar.arrange = Arrange::Together;
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn mac_mode_has_a_menu_bar_and_a_dock_on_every_screen() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0), (800.0, 600.0)] {
            for size in [32.0, 48.0, 72.0] {
                let (mut ctx, mut st) = screen(w, h);
                st.cfg.mac.on = true;
                st.cfg.mac.dock_size = size;
                st.tasks = (0..40).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect();
                let v = islands(&st, &sh, &mut ctx, None);
                assert_eq!(v.iter().map(|i| i.0).collect::<Vec<_>>(), [Island::MenuBar, Island::Apps], "the pill stays away until it has something to say");
                assert_eq!(v[0].1, rect(0.0, 0.0, w, MENU_H));
                let dock = v[1].1;
                assert!(dock.x >= 0.0 && dock.right() <= w && dock.bottom() == h - DOCK_GAP, "{dock:?} on {w}x{h}");
                assert!((dock.cx() - w / 2.0).abs() <= 1.0);
                st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
                let pill = islands(&st, &sh, &mut ctx, None)[2];
                assert!(pill.0 == Island::Pill && pill.1.y > MENU_H && pill.1.right() < w);
                // Panels keep clear of both.
                for from in [rect(w - 60.0, 0.0, 40.0, MENU_H), rect(w / 2.0, dock.y, 50.0, dock.h)] {
                    for r in [above(&st, ctx, from, (380.0, 300.0), 10.0), popover(&st, ctx, from, (380.0, 300.0)), at(&st, ctx, from.cx(), from.cy(), (200.0, 180.0))] {
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MENU_H && r.bottom() <= dock.y, "{r:?} on {w}x{h}");
                    }
                }
            }
        }
    }
    #[test]
    fn a_screen_can_go_without() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        ctx.monitor = 2;
        let display = |id, name: &str| smooth_platform::util::Monitor { id, name: name.into(), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: id == 1 };
        st.displays = vec![display(1, "A"), display(2, "B")];
        st.cfg.bar.all_screens = true;
        let all = ["A".to_string(), "B".to_string()];
        let has = |st: &State, ctx: &mut Ctx, i, grown| islands(st, &sh, ctx, grown).iter().any(|p| p.0 == i);
        for i in [Island::Status, Island::Pill, Island::Apps] {
            assert!(has(&st, &mut ctx, i, None));
            st.cfg.switch_on(&all, "B", Thing::Island(i));
            assert!(!has(&st, &mut ctx, i, None));
        }
        assert!(has(&st, &mut ctx, Island::Pill, Some((Island::Pill, (600.0, 400.0)))), "a panel needs its island");
        ctx.monitor = 1;
        assert!(has(&st, &mut ctx, Island::Apps, None));
        st.cfg.mac.on = true;
        st.cfg.switch_on(&all, "A", Thing::Part(Part::Dock));
        st.cfg.switch_on(&all, "B", Thing::Part(Part::TopBar));
        assert_eq!((strips(&st, 1).1, strips(&st, 2).0), (0.0, 0.0));
        assert!(!has(&st, &mut ctx, Island::Apps, None) && has(&st, &mut ctx, Island::MenuBar, None));
        ctx.monitor = 2;
        assert!(has(&st, &mut ctx, Island::Apps, None) && !has(&st, &mut ctx, Island::MenuBar, None));
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.arrange = Arrange::Together;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| !matches!(i, Island::ShowDesktop | Island::MenuBar)).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
