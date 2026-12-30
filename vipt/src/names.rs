//! What the registers of a pass hold, in a build that numbers them its own way.
//!
//! Every build translates the title's programs anew, and gives the entries of the title's tables registers of
//! its own choosing. Ours are written for the registers of VODKA 0.9.2. On another build the root signature we
//! make for a pass carries our names in the host's places, so ours read the same entries there.
//!
//! `registers.txt` is written by `tools/registers.py`: for each pass `want` with VODKA's registers, and `have`
//! for each other program known, by its bytes. A program that is not in it is looked up in what the host itself
//! keeps (`maps.rs`), and what was learned is kept beside the settings, in `builds.txt`. A way that cannot be
//! learned is not guessed: the picture then stays the title's, and the log and the menu say so.
use crate::root::{Param, SPACE, TABLES};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::*;

/// Where registers go that ours have no name for.
const NOWHERE: u32 = 77;

/// b: constants, t: root views, T and U: views in tables.
pub type Register = (u8, u32);
/// Registers and the entries they hold, as `b128=2:0`: the title's table, and the place in it.
pub type Entries = HashMap<Register, (u32, u32)>;
#[derive(Debug, Default, PartialEq)]
pub struct Names(HashMap<Register, u32>);
impl Names {
    pub fn of(&self, kind: D3D12_ROOT_PARAMETER_TYPE, range: D3D12_DESCRIPTOR_RANGE_TYPE, register: u32, space: u32) -> (u32, u32) {
        let class = match (kind, range, space) {
            (D3D12_ROOT_PARAMETER_TYPE_CBV, _, SPACE) if register >= 128 => b'b',
            // (From 248 on they are the host's own: the scene, the memory, the shifts.)
            (D3D12_ROOT_PARAMETER_TYPE_SRV, _, SPACE) if (128..248).contains(&register) => b't',
            (D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, TABLES) => b'T',
            (D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, D3D12_DESCRIPTOR_RANGE_TYPE_UAV, TABLES) => b'U',
            _ => return (register, space),
        };
        self.0.get(&(class, register)).map_or((register, NOWHERE), |&ours| (ours, space))
    }
}

fn fnv(bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}
/// The way a root signature is laid out, as a number (FNV-1a over what it is made of).
pub fn layout(params: &[Param]) -> u64 {
    let words = params.iter().flat_map(|p| {
        [p.kind.0 as u32, p.register, p.space, p.words].into_iter().chain(p.ranges.iter().flat_map(|r| [r.0.0 as u32, r.1, r.2, r.3]))
    });
    fnv(words.flat_map(u32::to_le_bytes))
}
/// A program, as a number: the same bytes read the same registers.
pub fn program(code: &[u8]) -> u64 {
    fnv(code.iter().copied())
}

struct Way {
    pass: String,
    layout: u64,
    program: u64,
    have: Entries,
}
#[derive(Default)]
struct Known {
    want: HashMap<String, Entries>,
    ways: Vec<Way>,
}
fn entries<'a>(words: impl Iterator<Item = &'a str>) -> Entries {
    words
        .filter_map(|w| {
            let (register, entry) = w.split_once('=')?;
            let (table, at) = entry.split_once(':')?;
            Some(((*register.as_bytes().first()?, register.get(1..)?.parse().ok()?), (table.parse().ok()?, at.parse().ok()?)))
        })
        .collect()
}
impl Known {
    fn read(&mut self, text: &str) {
        for line in text.lines() {
            let mut w = line.split_ascii_whitespace();
            let (Some(what @ ("want" | "have")), Some(pass)) = (w.next(), w.next()) else { continue };
            let mut number = || w.next().and_then(|l| u64::from_str_radix(l, 16).ok());
            let (Some(layout), Some(program)) = (number(), number()) else { continue };
            let have = entries(w);
            if what == "want" {
                self.want.insert(pass.to_owned(), have.clone());
            }
            self.ways.push(Way { pass: pass.to_owned(), layout, program, have });
        }
    }
    /// Our names for registers that hold these entries; none where they are the same.
    fn names(&self, hash: &str, have: &Entries) -> Option<Names> {
        let want = self.want.get(hash)?;
        if have.iter().all(|(register, entry)| want.get(register) == Some(entry)) {
            return None;
        }
        // The same entry may be there as a root view and in a table: each finds its own class.
        let ours = |register: &Register, entry| want.iter().find(|(o, e)| o.0 == register.0 && *e == entry).map(|(o, _)| (*register, o.1));
        Some(Names(have.iter().filter_map(|(register, entry)| ours(register, entry)).collect()))
    }
    fn of(&self, hash: &str, program: u64) -> Option<Option<Names>> {
        // A pass that none of ours stands on is only left out: its registers do not matter.
        if !self.want.contains_key(hash) {
            return Some(None);
        }
        self.ways.iter().find(|w| w.pass == hash && w.program == program).map(|w| self.names(hash, &w.have))
    }
    /// Where the host keeps no map: what every program known with that layout agrees on.
    fn alike(&self, hash: &str, layout: u64) -> Option<Entries> {
        let mut all = self.ways.iter().filter(|w| w.pass == hash && w.layout == layout);
        let first = all.next()?;
        all.all(|w| w.have == first.have).then(|| first.have.clone())
    }
    /// A program whose line leaves its layout open (0) was met: now it is known.
    fn laid(&mut self, hash: &str, program: u64, layout: u64) {
        for way in self.ways.iter_mut().filter(|w| w.pass == hash && w.program == program && w.layout == 0) {
            way.layout = layout;
        }
    }
}

fn known() -> &'static Mutex<Known> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let mut known = Known::default();
        known.read(include_str!("registers.txt"));
        if let Some(text) = crate::folder().and_then(|d| std::fs::read_to_string(d.join(LEARNED)).ok()) {
            known.read(&text);
        }
        Mutex::new(known)
    })
}
/// What was learned from the builds this mod ran in.
const LEARNED: &str = "builds.txt";
/// The names for that program of a pass, none where they are the same; `None` if it is not known.
pub fn of(hash: &str, program: u64) -> Option<Option<Names>> {
    known().lock().unwrap_or_else(|e| e.into_inner()).of(hash, program)
}
/// What ours read at a pass: VODKA's registers and the entries they hold.
pub fn wanted(hash: &str) -> Option<Entries> {
    known().lock().unwrap_or_else(|e| e.into_inner()).want.get(hash).cloned()
}
pub fn alike(hash: &str, layout: u64) -> Option<Entries> {
    known().lock().unwrap_or_else(|e| e.into_inner()).alike(hash, layout)
}
/// How a known program is laid out, as it is met: a second form of it that the host makes for its raw reflections is
/// another program, in none of its files, on the same root signature, and is known by that (`alike`).
pub fn laid(hash: &str, program: u64, layout: u64) {
    known().lock().unwrap_or_else(|e| e.into_inner()).laid(hash, program, layout);
}
/// From now on that program is known, and in the next runs too.
pub fn learn(hash: &str, layout: u64, program: u64, have: Entries) {
    let mut all: Vec<_> = have.iter().collect();
    all.sort();
    let mut line = format!("have {hash} {layout:016x} {program:016x}");
    for ((class, register), (table, at)) in all {
        use std::fmt::Write;
        let _ = write!(line, " {}{register}={table}:{at}", *class as char);
    }
    known().lock().unwrap_or_else(|e| e.into_inner()).ways.push(Way { pass: hash.to_owned(), layout, program, have });
    if let Some(at) = crate::folder().map(|d| d.join(LEARNED)) {
        use std::io::Write;
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(at).and_then(|mut f| writeln!(f, "{line}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Known {
        let mut known = Known::default();
        known.read(text);
        known
    }

    #[test]
    fn a_register_is_found_by_what_it_holds() {
        let known = read("# a line of words\nwant aa 1 11 b128=2:0 b134=1:8 T3=0:4\nhave aa 2 22 b131=1:8 b128=9:9 T7=0:4\n");
        let n = known.of("aa", 0x22).unwrap().unwrap();
        let of = |kind, range, r, s| n.of(kind, range, r, s);
        assert_eq!(of(D3D12_ROOT_PARAMETER_TYPE_CBV, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 131, SPACE), (134, SPACE));
        // What ours do not read has no name of ours, so it cannot be taken for another.
        assert_eq!(of(D3D12_ROOT_PARAMETER_TYPE_CBV, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 128, SPACE), (128, NOWHERE));
        assert_eq!(of(D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 7, TABLES), (3, TABLES));
        // The host's own stay.
        assert_eq!(of(D3D12_ROOT_PARAMETER_TYPE_SRV, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 248, SPACE), (248, SPACE));
        // Ours, and one that numbers alike though it is another program, need no names.
        assert_eq!(known.of("aa", 0x11), Some(None));
        assert_eq!(known.names("aa", &entries("b134=1:8 T3=0:4".split(' '))), None);
        // One that nothing is known of is said to be so, unless none of ours stands on it.
        assert_eq!(known.of("aa", 0x33), None);
        assert_eq!(known.of("bb", 0x33), Some(None));
    }

    #[test]
    fn a_layout_only_tells_where_all_agree() {
        let known = read("want aa 5 11 b128=2:0\nhave aa 5 22 b128=2:0\nwant bb 6 11 b128=2:0\nhave bb 6 22 b128=2:1\n");
        assert_eq!(known.alike("aa", 5), Some(entries("b128=2:0".split(' '))));
        assert_eq!(known.alike("bb", 6), None);
        assert_eq!(known.alike("aa", 7), None);
    }

    #[test]
    fn a_second_form_of_a_program_is_known_by_the_layout_of_the_first() {
        let mut known = read("want aa 0 0 T0=1:9\nhave aa 0 22 T4=1:9\nhave bb 0 22 T4=1:8\n");
        assert_eq!(known.alike("aa", 5), None);
        known.laid("aa", 0x33, 5);
        assert_eq!(known.alike("aa", 5), None);
        known.laid("aa", 0x22, 5);
        assert_eq!(known.alike("aa", 5), Some(entries("T4=1:9".split(' '))));
        assert_eq!(known.alike("bb", 5), None);
        // Once known it stays.
        known.laid("aa", 0x22, 6);
        assert_eq!(known.alike("aa", 6), None);
    }
}
