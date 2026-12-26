//! What an iPhone tells over Bluetooth about its notifications: the Apple Notification Center Service.
use std::collections::{HashMap, VecDeque};

/// The service and its three characteristics.
pub const SERVICE: u128 = 0x7905F431_B5CE_4E99_A40F_4B1E122D00D0;
pub const SOURCE: u128 = 0x9FBF120D_6301_42D9_8C58_25E699A21DBD;
pub const CONTROL: u128 = 0x69D1D8F3_45E1_49A8_9821_9BBDFDAAD9D9;
pub const DATA: u128 = 0x22EAC6E9_24D6_4BB5_BE44_B36ACE7C7BFB;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Added,
    Changed,
    Gone,
}
/// Something happened to a notification. What it says has to be asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint {
    pub kind: Kind,
    pub id: u32,
    pub silent: bool,
    /// It was there before we came.
    pub old: bool,
    pub call: bool,
    /// Calls that nobody took.
    pub missed: bool,
}
pub fn hint(b: &[u8]) -> Option<Hint> {
    let b: &[u8; 8] = b.get(..8)?.try_into().ok()?;
    let kind = match b[0] {
        0 => Kind::Added,
        1 => Kind::Changed,
        2 => Kind::Gone,
        _ => return None,
    };
    Some(Hint { kind, id: u32::from_le_bytes([b[4], b[5], b[6], b[7]]), silent: b[1] & 1 != 0, old: b[1] & 4 != 0, call: b[2] == 1, missed: b[2] == 2 })
}

const TITLE_MOST: u16 = 96;
const BODY_MOST: u16 = 320;
/// The numbers of the attributes in `ask`, in the order they are asked for.
const WANTED: [u8; 6] = [0, 1, 2, 3, 6, 7];

/// The question what a notification says.
pub fn ask(id: u32) -> Vec<u8> {
    let mut v = vec![0];
    v.extend(id.to_le_bytes());
    for a in WANTED {
        v.push(a);
        // Those that may be long need a limit.
        match a {
            1 | 2 => v.extend(TITLE_MOST.to_le_bytes()),
            3 => v.extend(BODY_MOST.to_le_bytes()),
            _ => {}
        }
    }
    v
}
/// The question what an app is called.
pub fn ask_name(app: &str) -> Vec<u8> {
    let mut v = vec![1];
    v.extend(app.bytes());
    v.extend([0, 0]);
    v
}
/// Say yes or no to it: answer or decline a call, or clear a notification.
pub fn answer(id: u32, yes: bool) -> Vec<u8> {
    let mut v = vec![2];
    v.extend(id.to_le_bytes());
    v.push(!yes as u8);
    v
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    /// What the phone calls its two answers; empty when it takes none.
    pub yes: String,
    pub no: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Text(Text),
    Name { app: String, name: String },
}

/// Puts the answers together, which come in pieces as large as the radio allows.
#[derive(Default)]
pub struct Reader(Vec<u8>);
/// No answer is longer than this, so what is has gone wrong.
const MOST: usize = 4096;
impl Reader {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn push(&mut self, part: &[u8]) -> Option<Reply> {
        self.0.extend(part);
        match read(&self.0) {
            Ok(None) if self.0.len() < MOST => None,
            Ok(r) => {
                self.0.clear();
                r
            }
            Err(()) => {
                self.0.clear();
                None
            }
        }
    }
}
/// `Ok(None)`: there is more to come. `Err`: this is no answer.
fn read(b: &[u8]) -> Result<Option<Reply>, ()> {
    let attribute = |at: &mut usize, want: u8| -> Result<Option<String>, ()> {
        let Some(head) = b.get(*at..*at + 3) else { return Ok(None) };
        if head[0] != want {
            return Err(());
        }
        let n = u16::from_le_bytes([head[1], head[2]]) as usize;
        let Some(s) = b.get(*at + 3..*at + 3 + n) else { return Ok(None) };
        *at += 3 + n;
        // A limit may cut a letter in two.
        Ok(Some(String::from_utf8_lossy(s).trim_end_matches('\u{fffd}').to_string()))
    };
    match b.first() {
        None => Ok(None),
        Some(0) => {
            let Some(id) = b.get(1..5) else { return Ok(None) };
            let (mut at, mut v) = (5, vec![]);
            for a in WANTED {
                match attribute(&mut at, a)? {
                    Some(s) => v.push(s),
                    None => return Ok(None),
                }
            }
            let mut v = v.into_iter();
            let mut next = || v.next().unwrap_or_default();
            Ok(Some(Reply::Text(Text { id: u32::from_le_bytes([id[0], id[1], id[2], id[3]]), app: next(), title: next(), subtitle: next(), body: next(), yes: next(), no: next() })))
        }
        Some(1) => {
            let Some(end) = b[1..].iter().position(|c| *c == 0) else { return Ok(None) };
            let app = String::from_utf8_lossy(&b[1..1 + end]).into_owned();
            Ok(attribute(&mut (end + 2), 0)?.map(|name| Reply::Name { app, name }))
        }
        Some(_) => Err(()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u32,
    /// Bundle id, such as `net.whatsapp.WhatsApp`.
    pub app: String,
    pub name: String,
    pub title: String,
    pub body: String,
    pub call: bool,
    pub missed: bool,
    pub silent: bool,
    pub old: bool,
    pub yes: String,
    pub no: String,
    /// Seconds since 1970, UTC: when we heard of it.
    pub at: i64,
}

/// The conversation with a phone. It takes one question at a time.
#[derive(Default)]
pub struct Talk {
    pub items: Vec<Item>,
    hints: HashMap<u32, Hint>,
    names: HashMap<String, String>,
    queue: VecDeque<Vec<u8>>,
    waiting: Option<Vec<u8>>,
    reader: Reader,
}
/// How many notifications are kept.
const KEEP: usize = 60;
impl Talk {
    /// Something in the list has changed.
    pub fn heard(&mut self, h: Hint) -> bool {
        if h.kind == Kind::Gone {
            self.hints.remove(&h.id);
            let n = self.items.len();
            self.items.retain(|i| i.id != h.id);
            return n != self.items.len();
        }
        self.hints.insert(h.id, h);
        let q = ask(h.id);
        if !self.queue.contains(&q) {
            // Somebody who calls does not wait behind the notifications of the morning.
            if h.call {
                self.queue.push_front(q)
            } else {
                self.queue.push_back(q)
            }
        }
        false
    }
    /// What to ask next, unless an answer is still on its way.
    pub fn ask(&mut self) -> Option<Vec<u8>> {
        if self.waiting.is_some() {
            return None;
        }
        // It may be gone by now, and the phone answers such a question with an error.
        while let Some(q) = self.queue.pop_front() {
            let gone = q[0] == 0 && !self.hints.contains_key(&u32::from_le_bytes([q[1], q[2], q[3], q[4]]));
            if !gone {
                self.reader.clear();
                self.waiting = Some(q.clone());
                return Some(q);
            }
        }
        None
    }
    /// It was refused, or nothing came back.
    pub fn give_up(&mut self) {
        self.waiting = None;
        self.reader.clear();
    }
    /// A piece of an answer. The notification it completes, if it does.
    pub fn data(&mut self, part: &[u8], now: i64) -> Option<Item> {
        let r = self.reader.push(part)?;
        self.waiting = None;
        match r {
            Reply::Name { app, name } => {
                for i in self.items.iter_mut().filter(|i| i.app == app) {
                    i.name = name.clone();
                }
                self.names.insert(app, name);
                None
            }
            Reply::Text(t) => {
                let h = *self.hints.get(&t.id)?;
                let name = self.names.get(&t.app).cloned().unwrap_or_else(|| {
                    if !t.app.is_empty() {
                        self.queue.push_back(ask_name(&t.app));
                    }
                    known(&t.app)
                });
                let body = [t.subtitle, t.body].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
                let at = self.items.iter().find(|i| i.id == t.id).map_or(now, |i| i.at);
                let item = Item { id: t.id, app: t.app, name, title: t.title, body, call: h.call, missed: h.missed, silent: h.silent, old: h.old || h.kind == Kind::Changed, yes: t.yes, no: t.no, at };
                self.items.retain(|i| i.id != item.id);
                self.items.insert(0, item.clone());
                self.items.sort_by_key(|i| std::cmp::Reverse(i.at));
                self.items.truncate(KEEP);
                Some(item)
            }
        }
    }
}
/// What an app is called until the phone says so.
fn known(app: &str) -> String {
    match app {
        "com.apple.mobilephone" | "com.apple.InCallService" => "Phone".into(),
        "com.apple.MobileSMS" => "Messages".into(),
        "com.apple.mobilemail" => "Mail".into(),
        "com.apple.facetime" => "FaceTime".into(),
        "" => "iPhone".into(),
        a => {
            let last = a.rsplit('.').next().unwrap_or(a);
            let mut c = last.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text(id: u32, parts: [&str; 6]) -> Vec<u8> {
        let mut v = vec![0];
        v.extend(id.to_le_bytes());
        for (a, s) in WANTED.into_iter().zip(parts) {
            v.push(a);
            v.extend((s.len() as u16).to_le_bytes());
            v.extend(s.bytes());
        }
        v
    }
    fn come(id: u32, category: u8) -> Hint {
        hint(&[&[0, 0b11000, category, 1][..], &id.to_le_bytes()].concat()).unwrap()
    }

    #[test]
    fn a_hint_is_eight_bytes() {
        let h = hint(&[0, 0b11001, 1, 1, 0x34, 0x12, 0, 0]).unwrap();
        assert_eq!((h.kind, h.id, h.silent, h.old, h.call, h.missed), (Kind::Added, 0x1234, true, false, true, false));
        assert!(hint(&[2, 0, 0, 0, 1, 0, 0]).is_none());
        assert!(hint(&[9; 8]).is_none());
    }
    #[test]
    fn answers_come_in_pieces() {
        let all = text(7, ["net.whatsapp.WhatsApp", "রহিম", "", "কেমন আছো?", "", "Clear"]);
        for size in [1, 20, 50, 500] {
            let mut r = Reader::default();
            let mut out = all.chunks(size).filter_map(|p| r.push(p));
            let Some(Reply::Text(t)) = out.next() else { panic!("pieces of {size}") };
            assert_eq!((t.id, t.title.as_str(), t.body.as_str(), t.no.as_str()), (7, "রহিম", "কেমন আছো?", "Clear"));
        }
    }
    #[test]
    fn a_letter_cut_in_two_is_left_out() {
        let mut v = text(1, ["a", "b", "", "", "", ""]);
        v.truncate(5 + 4);
        v.extend([1, 2, 0, b'x', 0xE0, 2, 0, 0, 3, 0, 0, 6, 0, 0, 7, 0, 0]);
        let Some(Reply::Text(t)) = Reader::default().push(&v) else { panic!() };
        assert_eq!(t.title, "x");
    }
    #[test]
    fn nonsense_does_not_stop_what_follows() {
        let mut r = Reader::default();
        assert_eq!(r.push(&[9, 9, 9]), None);
        assert!(r.push(&text(3, ["a", "b", "c", "d", "e", "f"])).is_some());
    }
    #[test]
    fn a_call_goes_first_and_names_are_asked_for_once() {
        let mut t = Talk::default();
        t.heard(come(1, 4));
        t.heard(come(2, 4));
        t.heard(come(3, 1));
        assert_eq!(t.ask(), Some(ask(3)));
        assert_eq!(t.ask(), None, "one at a time");
        let i = t.data(&text(3, ["com.apple.mobilephone", "Ma", "", "Incoming Call", "Answer", "Decline"]), 100).unwrap();
        assert!(i.call && i.name == "Phone" && i.yes == "Answer");
        t.heard(Hint { kind: Kind::Gone, ..come(1, 4) });
        assert_eq!(t.ask(), Some(ask(2)), "nobody asks for what is gone");
        t.data(&text(2, ["com.example.chat", "A", "", "B", "", ""]), 101);
        assert_eq!(t.ask(), Some(ask_name("com.apple.mobilephone")));
        t.data(&[&[1][..], b"com.apple.mobilephone\0", &[0, 5, 0], b"Phone"].concat(), 101);
        assert_eq!(t.ask(), Some(ask_name("com.example.chat")));
        t.data(&[&[1][..], b"com.example.chat\0", &[0, 4, 0], b"Chat"].concat(), 101);
        assert_eq!(t.items[0].name, "Chat");
        assert_eq!(t.ask(), None);
        assert!(t.heard(Hint { kind: Kind::Gone, ..come(3, 1) }));
        assert_eq!(t.items.len(), 1);
    }
    #[test]
    fn answers_to_the_phone() {
        assert_eq!(answer(0x0102, true), [2, 2, 1, 0, 0, 0]);
        assert_eq!(answer(0x0102, false), [2, 2, 1, 0, 0, 1]);
        assert_eq!(ask_name("a.b"), b"\x01a.b\0\0");
    }
}
