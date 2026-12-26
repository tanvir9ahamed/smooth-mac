//! The computers Remote Desktop remembers: those pinned to its icon and those used lately. Windows keeps them in its
//! "jump lists", compound files with one shortcut in each stream and an index called `DestList`.

/// A computer to connect to, or a file with everything about such a connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remote {
    /// Name or address, or the path of an `.rdp` file.
    pub to: String,
    pub pinned: bool,
}
impl Remote {
    pub fn is_file(&self) -> bool {
        self.to.to_ascii_lowercase().ends_with(".rdp")
    }
    pub fn name(&self) -> &str {
        if self.is_file() {
            let n = self.to.rsplit(['\\', '/']).next().unwrap_or(&self.to);
            &n[..n.len() - 4]
        } else {
            &self.to
        }
    }
    /// What to call `mstsc` with. Nothing that could be more than one argument.
    pub fn args(&self) -> Option<String> {
        let bad = self.to.is_empty() || self.to.starts_with('/') || self.to.chars().any(|c| c == '"' || c.is_control());
        (!bad).then(|| if self.is_file() { format!("\"{}\"", self.to) } else { format!("/v:\"{}\"", self.to) })
    }
}

/// Pinned ones first, in their order, then the others; each once.
pub fn merge(lists: Vec<Remote>, recent: Vec<String>) -> Vec<Remote> {
    let mut out: Vec<Remote> = vec![];
    let (pinned, others): (Vec<_>, Vec<_>) = lists.into_iter().partition(|r| r.pinned);
    for r in pinned.into_iter().chain(others).chain(recent.into_iter().map(|to| Remote { to, pinned: false })) {
        if r.args().is_some() && !out.iter().any(|o| o.to.eq_ignore_ascii_case(&r.to)) {
            out.push(r);
        }
    }
    out
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?))
}
fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}
fn wide(d: &[u8]) -> String {
    String::from_utf16_lossy(&d.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
}

/// The streams of a compound file, by name.
fn streams(d: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    const END: u32 = 0xFFFF_FFFA;
    if !d.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return None;
    }
    let size = 1usize << u16_at(d, 30).filter(|s| matches!(s, 9 | 12))?;
    let sector = |n: u32| d.get((n as usize + 1).checked_mul(size)?..)?.get(..size);
    let most = d.len() / size + 1;
    // Where the table of sectors is: 109 places in the header, and more behind it.
    let mut places: Vec<u32> = (0..109).filter_map(|i| u32_at(d, 76 + i * 4)).filter(|n| *n < END).collect();
    let mut next = u32_at(d, 68)?;
    for _ in 0..most {
        let Some(s) = (next < END).then(|| sector(next)).flatten() else { break };
        places.extend((0..size / 4 - 1).filter_map(|i| u32_at(s, i * 4)).filter(|n| *n < END));
        next = u32_at(s, size - 4)?;
    }
    let table: Vec<u32> = places.iter().take(most).filter_map(|p| sector(*p)).flat_map(|s| (0..size / 4).filter_map(|i| u32_at(s, i * 4))).collect();
    let chain = |mut n: u32| {
        let mut out = vec![];
        for _ in 0..most {
            let Some(s) = (n < END).then(|| sector(n)).flatten() else { break };
            out.extend_from_slice(s);
            n = table.get(n as usize).copied().unwrap_or(u32::MAX);
        }
        out
    };
    let folder = chain(u32_at(d, 48)?);
    let entry = |e: &[u8]| {
        let name = wide(e.get(..(u16_at(e, 64)? as usize).clamp(2, 64) - 2)?);
        Some((name, e[66], u32_at(e, 116)?, u32_at(e, 120)? as usize))
    };
    let entries: Vec<_> = folder.as_chunks::<128>().0.iter().filter_map(|e| entry(e)).collect();
    // Small streams share a big one, with a table of their own.
    let small = chain(entries.iter().find(|e| e.1 == 5)?.2);
    let small_table: Vec<u32> = chain(u32_at(d, 60)?).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
    let read = |start: u32, len: usize| {
        if len >= 4096 {
            let mut v = chain(start);
            v.truncate(len);
            return v;
        }
        let (mut v, mut n) = (vec![], start);
        while v.len() < len {
            let at = n as usize;
            let Some(s) = at.checked_mul(64).and_then(|a| small.get(a..a + 64)) else { break };
            v.extend_from_slice(s);
            n = small_table.get(at).copied().unwrap_or(u32::MAX);
        }
        v.truncate(len);
        v
    };
    Some(entries.iter().filter(|e| e.1 == 2).map(|e| (e.0.clone(), read(e.2, e.3))).collect())
}

/// What the index says about each entry: its stream, its place among the pinned ones, its path.
fn index(d: &[u8]) -> Vec<(String, Option<u32>, String)> {
    let mut out = vec![];
    let new = u32_at(d, 0).is_some_and(|v| v >= 3);
    let mut at = 32;
    let (len_at, tail) = if new { (128, 4) } else { (112, 0) };
    while let (Some(id), Some(pin), Some(len)) = (u32_at(d, at + 88), u32_at(d, at + 108), u16_at(d, at + len_at)) {
        let text = at + len_at + 2;
        let Some(path) = d.get(text..text + len as usize * 2) else { break };
        out.push((format!("{id:x}"), (pin != u32::MAX).then_some(pin), wide(path)));
        at = text + path.len() + tail;
    }
    out
}

/// The arguments a shortcut calls its program with.
fn arguments(d: &[u8]) -> Option<String> {
    let flags = u32_at(d, 20).filter(|_| d.starts_with(&[0x4C, 0, 0, 0]))?;
    let has = |bit: u32| flags & 1 << bit != 0;
    let mut at = 76;
    if has(0) {
        at += 2 + u16_at(d, at)? as usize;
    }
    if has(1) {
        at += u32_at(d, at)? as usize;
    }
    // Description, relative path, folder, arguments.
    for bit in 2..=5 {
        if has(bit) {
            let n = u16_at(d, at)? as usize * if has(7) { 2 } else { 1 };
            let text = d.get(at + 2..at + 2 + n)?;
            if bit == 5 {
                return Some(if has(7) { wide(text) } else { String::from_utf8_lossy(text).into_owned() });
            }
            at += 2 + n;
        }
    }
    None
}
/// `/v:"server:3390" /f`
fn host(args: &str) -> Option<String> {
    let at = args.to_ascii_lowercase().find("/v:")?;
    let rest = args.get(at + 3..)?.trim_start();
    let h = match rest.strip_prefix('"') {
        Some(q) => q.split('"').next()?,
        None => rest.split_whitespace().next()?,
    };
    Some(h.trim().to_string()).filter(|h| !h.is_empty())
}

/// The remote computers in one jump list, pinned ones first. Those of other programs have none.
pub fn jump_list(d: &[u8]) -> Vec<Remote> {
    let Some(all) = streams(d) else { return vec![] };
    let Some((_, list)) = all.iter().find(|s| s.0 == "DestList") else { return vec![] };
    let mut entries = index(list);
    entries.sort_by_key(|e| e.1.unwrap_or(u32::MAX));
    let one = |(id, pin, path): (String, Option<u32>, String)| {
        let args = all.iter().find(|s| s.0.eq_ignore_ascii_case(&id)).and_then(|s| arguments(&s.1));
        let to = args.as_deref().and_then(host).or_else(|| path.to_ascii_lowercase().ends_with(".rdp").then_some(path))?;
        Some(Remote { to, pinned: pin.is_some() })
    };
    entries.into_iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Written by Windows: what Explorer has pinned.
    const PINS: &[u8] = include_bytes!("../tests/data/pins.automaticDestinations-ms");
    fn text(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect()
    }
    fn link(args: &str) -> Vec<u8> {
        let mut d = vec![0u8; 76];
        d[0] = 0x4C;
        // An id list, a description, arguments; wide letters.
        d[20..24].copy_from_slice(&(1u32 | 1 << 2 | 1 << 5 | 1 << 7).to_le_bytes());
        d.extend([3, 0, 9, 9, 9]);
        for s in ["Server", args] {
            d.extend((s.encode_utf16().count() as u16).to_le_bytes());
            d.extend(text(s));
        }
        d
    }
    /// A compound file with small streams only.
    fn file(list: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let pad = |v: &mut Vec<u8>, n: usize| v.resize(v.len().next_multiple_of(n), 0);
        let (mut small, mut table, mut folder) = (vec![], vec![], vec![]);
        let mut entry = |name: &str, kind: u8, start: u32, len: usize| {
            let mut e = text(name);
            let n = e.len() as u16 + 2;
            e.resize(128, 0);
            e[64..66].copy_from_slice(&n.to_le_bytes());
            e[66] = kind;
            e[116..120].copy_from_slice(&start.to_le_bytes());
            e[120..124].copy_from_slice(&(len as u32).to_le_bytes());
            folder.extend(e);
        };
        entry("Root Entry", 5, 100, 0);
        for (name, data) in list {
            let start = small.len() / 64;
            small.extend(data);
            pad(&mut small, 64);
            table.extend((start + 1..small.len() / 64).map(|n| n as u32).chain([0xFFFF_FFFE]));
            entry(name, 2, start as u32, data.len());
        }
        let mut table: Vec<u8> = table.iter().flat_map(|n| n.to_le_bytes()).collect();
        for v in [&mut small, &mut table, &mut folder] {
            pad(v, 512);
        }
        // Sector 0 is the table of sectors.
        let (mut fat, mut starts, mut body) = (vec![0xFFFF_FFFDu32], vec![], vec![]);
        for v in [folder, table, small] {
            starts.push(fat.len() as u32);
            let n = v.len() / 512;
            fat.extend((1..n).map(|i| starts.last().unwrap() + i as u32).chain([0xFFFF_FFFE]));
            body.extend(v);
        }
        body[116..120].copy_from_slice(&starts[2].to_le_bytes());
        fat.resize(128, u32::MAX);
        let mut d = vec![0u8; 512];
        d[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        d[30] = 9;
        for (at, v) in [(48, starts[0]), (60, starts[1]), (68, 0xFFFF_FFFE), (76, 0)] {
            d[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
        }
        d[80..512].fill(0xFF);
        d.extend(fat.iter().flat_map(|n| n.to_le_bytes()));
        d.extend(body);
        d
    }
    fn list(entries: &[(u32, u32, &str)]) -> Vec<u8> {
        let mut d = vec![0u8; 32];
        d[0] = 4;
        for (id, pin, path) in entries {
            let mut e = vec![0u8; 128];
            e[88..92].copy_from_slice(&id.to_le_bytes());
            e[108..112].copy_from_slice(&pin.to_le_bytes());
            e.extend((path.encode_utf16().count() as u16).to_le_bytes());
            e.extend(text(path));
            e.extend([0; 4]);
            d.extend(e);
        }
        d
    }

    #[test]
    fn reads_what_windows_wrote() {
        let all = streams(PINS).unwrap();
        let d = &all.iter().find(|s| s.0 == "DestList").unwrap().1;
        let v = index(d);
        assert_eq!(v.len(), u32_at(d, 4).unwrap() as usize, "every entry is found");
        assert!(v.iter().all(|e| e.2.starts_with("knownfolder:{") && all.iter().any(|s| s.0 == e.0)), "{v:?}");
        assert_eq!(v.iter().filter(|e| e.1.is_some()).count(), u32_at(d, 8).unwrap() as usize);
        assert!(jump_list(PINS).is_empty());
    }
    #[test]
    fn pinned_computers_come_first() {
        let d = file(&[
            ("DestList", list(&[(10, u32::MAX, "a"), (2, 1, "b"), (3, 0, "c"), (4, u32::MAX, r"C:\Work\Office.rdp"), (5, u32::MAX, "e")])),
            ("a", link("/v:\"192.0.2.7\"")),
            ("2", link("/v:office.example:3390 /f")),
            ("3", link("/V:\"192.0.2.1\"")),
            ("5", link("/something")),
        ]);
        let v = merge(jump_list(&d), vec!["192.0.2.7".into(), "OFFICE.example:3390".into(), "192.0.2.9".into(), "bad\" /x".into()]);
        let is: Vec<_> = v.iter().map(|r| (r.name(), r.pinned)).collect();
        assert_eq!(is, [("192.0.2.1", true), ("office.example:3390", true), ("192.0.2.7", false), ("Office", false), ("192.0.2.9", false)]);
        assert_eq!(v[0].args().as_deref(), Some("/v:\"192.0.2.1\""));
        assert_eq!(v[3].args().as_deref(), Some("\"C:\\Work\\Office.rdp\""));
    }
    #[test]
    fn damaged_files_do_no_harm() {
        let mut x = 0x9E37_79B9u32;
        let mut roll = |n: usize| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as usize % n
        };
        for _ in 0..3000 {
            let mut d = PINS.to_vec();
            for _ in 0..4 {
                let at = if roll(2) == 0 { roll(600) } else { roll(d.len()) };
                d[at] = roll(256) as u8;
            }
            d.truncate(d.len() - if roll(3) == 0 { roll(d.len()) } else { 0 });
            jump_list(&d);
            arguments(&d[roll(d.len().max(1)).min(d.len())..]);
        }
    }
}
