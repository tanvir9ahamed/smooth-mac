//! The iPhone: what it tells, who calls, and the way to its screen.
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::ancs::Item;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::phone::Stage;

const PAD: f32 = 18.0;
const ROW: f32 = 64.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (400.0, 520.0f32.min(ctx.h - 90.0))
}

/// Those that are not calls to answer now.
fn quiet(st: &State) -> impl Iterator<Item = &Item> {
    st.phone.items.iter().filter(|i| !i.call)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut foot = a.cut_bottom(66.0);
    a.cut_bottom(10.0);
    let on = st.cfg.tools.phone;
    let p = &st.phone;

    let mut head = a.cut_top(44.0);
    a.cut_top(10.0);
    let mark = head.cut_left(40.0).center(38.0, 38.0);
    ui.p.fill(mark, 11.0, c.good);
    ui.p.icon(g::PHONE, mark, 20.0, smooth_core::color::Color::WHITE);
    head.cut_left(12.0);
    if on {
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::REFRESH, tr("Refresh"), Act::PhoneLook);
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::POWER, "Disconnect", Act::Phone(false)).tip = Some("Disconnect".into());
    }
    let says = match p.stage {
        _ if !on => "Not connected",
        Stage::On => "Connected over Bluetooth",
        Stage::Looking => "Looking for it…",
        Stage::Off => "Bluetooth is off",
        Stage::Alone => "No iPhone is paired",
        Stage::Silent => "Paired, but not here or not sharing",
    };
    ui.text(if p.name.is_empty() { "iPhone" } else { &p.name }, rect(head.x, head.y + 2.0, head.w, 21.0), 15.0, 600, c.text);
    ui.text(says, rect(head.x, head.y + 23.0, head.w, 18.0), 12.5, 400, if on && p.stage == Stage::On { c.good } else { c.dim });

    // The way to its screen is always there: it does not need Bluetooth.
    ui.p.fill(foot, 16.0, c.card);
    foot = foot.inset(12.0, 0.0);
    ui.p.icon(g::CAST, foot.cut_left(24.0), 18.0, c.text);
    foot.cut_left(10.0);
    let b = foot.cut_right(96.0).center(96.0, 34.0);
    foot.cut_right(8.0);
    ui.button(b, None, "Mirror", Kind::Primary, Act::Mirror);
    ui.text("Screen mirroring", rect(foot.x, foot.cy() - 19.0, foot.w, 19.0), 13.0, 600, c.text);
    ui.text("Over your Wi-Fi, with AirPlay", rect(foot.x, foot.cy() + 1.0, foot.w, 17.0), 11.5, 400, c.dim);

    if !on {
        let h =
            ui.para("See the calls and notifications of your iPhone here. The phone sends them over Bluetooth, straight to this PC: no account, and nothing to install on the phone.", a, 13.5, c.dim);
        a.cut_top(h + 16.0);
        ui.button(a.cut_top(40.0), Some(g::BLUETOOTH), "Connect iPhone", Kind::Primary, Act::Phone(true));
        a.cut_top(16.0);
        return steps(ui, a);
    }
    match p.stage {
        Stage::On => {}
        Stage::Looking => return ui.empty(a, g::BLUETOOTH, "Looking for your iPhone…", "It should be near, with Bluetooth on"),
        Stage::Off => {
            ui.empty(rect(a.x, a.y, a.w, a.h - 60.0), g::BLUETOOTH, "Bluetooth is off", "This PC needs it to hear the iPhone");
            ui.button(rect(a.cx() - 100.0, a.cy() + 24.0, 200.0, 36.0), None, "Turn on Bluetooth", Kind::Primary, Act::Bluetooth(true));
            return;
        }
        Stage::Alone | Stage::Silent => {
            ui.button(a.cut_top(38.0), Some(g::BLUETOOTH), "Open Bluetooth settings", Kind::Primary, Act::Url("ms-settings:bluetooth".into()));
            a.cut_top(14.0);
            steps(ui, a);
            return;
        }
    }
    for i in p.items.iter().filter(|i| i.call) {
        let r = a.cut_top(72.0);
        a.cut_top(8.0);
        ui.p.fill(r, 16.0, c.good.alpha(0.18));
        let mut q = r.inset(14.0, 0.0);
        for (yes, glyph, col, label) in [(true, g::ANSWER, c.good, "Answer"), (false, g::DECLINE, c.bad, "Decline")] {
            // The phone says which answers it takes.
            if if yes { i.yes.is_empty() } else { i.no.is_empty() } {
                continue;
            }
            let b = q.cut_right(48.0).center(40.0, 40.0);
            ui.p.circle(b.cx(), b.cy(), 20.0, col);
            ui.p.icon(glyph, b, 17.0, smooth_core::color::Color::WHITE);
            ui.spot(b, label, 20.0, Act::PhoneAnswer(i.id, yes)).tip = Some(label.into());
        }
        ui.text(&i.title, rect(q.x, r.cy() - 21.0, q.w, 22.0), 15.0, 600, c.text);
        ui.text(if i.body.is_empty() { "Calling" } else { &i.body }, rect(q.x, r.cy() + 2.0, q.w, 18.0), 12.5, 400, c.dim);
    }
    let n = quiet(st).count();
    if n == 0 {
        return ui.empty(a, g::BELL, "Nothing new", "What your iPhone tells you waits here");
    }
    ui.out.body = Some((a, n as f32 * ROW));
}

fn steps(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    for (n, s) in [
        "On the PC: Settings › Bluetooth › Add device. On the iPhone open Settings › Bluetooth, and choose it from the list on the PC.",
        "On the iPhone: Settings › Bluetooth, touch the ⓘ next to the name of this PC, and turn on “Share System Notifications”.",
        "That is all. From then on it connects by itself whenever the phone is near.",
    ]
    .iter()
    .enumerate()
    {
        let h = ui.p.shared().measure(s, 12.5, 400, Some(a.w - 36.0)).1.max(24.0);
        let mut r = a.cut_top(h + 12.0);
        let dot = r.cut_left(24.0);
        ui.p.circle(dot.cx(), dot.y + 11.0, 11.0, c.track);
        ui.center(&(n + 1).to_string(), rect(dot.x, dot.y, 24.0, 22.0), 12.0, 600, c.text);
        r.cut_left(12.0);
        ui.para(s, r, 12.5, c.dim);
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for i in quiet(st) {
        let mut r = a.cut_top(ROW).inset(0.0, 3.0);
        ui.p.fill(r, 14.0, c.card);
        r = r.inset(12.0, 0.0);
        if !i.no.is_empty() {
            ui.icon_button(r.cut_right(28.0).center(26.0, 26.0), g::CLOSE, tr("Dismiss"), Act::PhoneAnswer(i.id, false));
        }
        let glyph = if i.missed { g::DECLINE } else { g::BELL };
        let badge = r.cut_left(32.0).center(32.0, 32.0);
        ui.p.fill(badge, 9.0, if i.missed { c.bad.alpha(0.25) } else { c.track });
        ui.p.icon(glyph, badge, 14.0, if i.missed { c.bad } else { c.text });
        r.cut_left(10.0);
        let when = super::home::ago(st, i.at);
        let w = ui.p.measure(&when, 11.0, 400) + 6.0;
        ui.right(&when, rect(r.right() - w, r.y + 7.0, w, 16.0), 11.0, 400, c.faint);
        let title = if i.title.is_empty() { i.name.clone() } else { format!("{} · {}", i.title, i.name) };
        ui.text(&title, rect(r.x, r.y + 5.0, r.w - w - 4.0, 19.0), 12.5, 600, c.text);
        ui.p.text(&i.body.replace('\n', " "), rect(r.x, r.y + 23.0, r.w, 31.0), smooth_compose::TextStyle { size: 11.5, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    }
}
