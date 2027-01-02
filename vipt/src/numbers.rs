//! Builds whose programs find the title's views by number (larp-more-better).
//!
//! There every pass has one and the same root signature: some addresses of constants, twelve words, and the
//! address of a block. Words and block hold numbers of places in the one heap of views; which word is for which
//! entry of the title's tables is in the map that the build keeps with each program, in its store of shaders.
//!
//! Ours are written for VODKA, where each entry has a register. So they get a root signature of their own here:
//! a table of one view for each register they read, led to the place the number says, and in the place of the
//! title's lists a small one of ours that holds the numbers. The heap itself is laid out as VODKA's is, so what
//! rays find through the title's own handles needs no change.
use crate::list::{Kind, State};
use crate::names::Entries;
use crate::root::{self, Param, SPACE, TABLES};
use std::collections::HashMap;
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::*;

/// The arguments of that one root signature that we read.
const WORDS: u32 = 4;
const BLOCK: u32 = 5;
const PROMOTED: u32 = 10;
const FIXED: u32 = 18;
/// The last place of the heap: an empty view.
const NOTHING: u32 = 999_999;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// One of the twelve words, or one of the block.
    Word(u8),
    Block(u32),
}
/// Where the number of a view is, and how far into the view what the title means begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    at: Place,
    shift: Option<Place>,
    /// It is also in the pass's own table of views, there.
    fixed: Option<u8>,
    raw: bool,
    written: bool,
}
/// What a program of the build's reads of the title's tables: by table and entry.
#[derive(Debug, Default, PartialEq)]
pub struct Map {
    constants: HashMap<(u32, u32), u32>,
    views: HashMap<(u32, u32), Vec<Seen>>,
    tops: HashMap<(u32, u32), Place>,
}
impl Map {
    fn seen(&self, entry: (u32, u32), written: bool) -> Option<Seen> {
        self.views.get(&entry)?.iter().find(|s| s.written == written).copied()
    }
    /// For the lists: buffers are read whole there.
    fn listed(&self, entry: (u32, u32)) -> Option<Seen> {
        let all = self.views.get(&entry)?;
        all.iter().find(|s| s.raw).or(all.first()).copied()
    }
}

// ------------------------------------------------------- the store of shaders
struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn half(&mut self) -> Option<u32> {
        self.take(2).map(|b| u32::from(u16::from_le_bytes([b[0], b[1]])))
    }
    fn word(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn long(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))
    }
    fn skip(&mut self, each: usize) -> Option<()> {
        let n = self.word()? as usize;
        self.take(n.checked_mul(each)?).map(|_| ())
    }
    fn place(&mut self) -> Option<Option<Place>> {
        Some(match self.byte()? {
            0 => Some(Place::Word(self.byte()?)),
            1 => Some(Place::Block(self.word()?)),
            // (By material: no pass of ours has any.)
            2 => {
                self.word()?;
                None
            }
            _ => return None,
        })
    }
    fn perhaps<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        match self.byte()? {
            0 => Some(None),
            1 => read(self).map(Some),
            _ => None,
        }
    }
    /// What goes with a view: its length, step, shift and whether it is there.
    fn about(&mut self) -> Option<Option<Place>> {
        self.perhaps(Self::place)?;
        self.perhaps(Self::word)?;
        let shift = self.perhaps(Self::place)?.flatten();
        self.perhaps(Self::word)?;
        Some(shift)
    }
}
const FORMAT: &[u8] = b"VPC9";
/// Before the hash of the title's program: a mark of the store, the format, and what the entry was made with.
const HASH_AT: usize = 32 + 4 + (4 + 4 * 32 + 8) + 4 + 1 + 1 + 4;
/// The hash and the program of an entry, and its map.
fn read(entry: &[u8]) -> Option<(u64, &[u8], Map)> {
    if entry.get(32..36)? != FORMAT {
        return None;
    }
    let mut r = Bytes(entry.get(HASH_AT..)?);
    let hash = r.long()?;
    let n = r.word()? as usize;
    let code = r.take(n)?;
    r.take(3)?;
    r.perhaps(Bytes::word)?;
    r.take(5)?;
    r.skip(1)?;
    let mut views = Vec::new();
    for _ in 0..r.word()? {
        let what = r.word()?;
        r.word()?;
        let kind = r.take(4)?;
        r.take(4 + 3 + 4)?;
        r.skip(1)?;
        let at = r.place()?;
        let shift = r.about()?;
        views.push((what, kind[0] != 0, kind[1] == 0, at, shift));
    }
    for _ in 0..r.word()? {
        r.take(4 + 4 + 4 + 4 + 3)?;
        r.skip(1)?;
        r.take(8)?;
        r.about()?;
    }
    for i in 0..12 {
        let head = r.take(9)?;
        if i >= 4 && head[5..] != [0; 4] {
            r.take(8)?;
        }
    }
    r.take(4 + 1 + 4 + 4)?;
    if r.byte()? != 0 {
        r.take(9)?;
        r.skip(10)?;
    }
    r.take(12 + 32 + 2 + 1)?;
    r.skip(6)?;
    let mut map = Map::default();
    for i in 0..12 {
        match r.byte()? {
            0 | 1 => {}
            2 => {
                r.byte()?;
            }
            3 => {
                let table = u32::from(r.byte()?);
                map.constants.insert((table, r.half()?), if i < 4 { i } else { PROMOTED + i - 4 });
            }
            _ => return None,
        }
    }
    for _ in 0..r.word()? {
        r.take(4 + 2)?;
        r.perhaps(Bytes::word)?;
        r.word()?;
    }
    let mut from = HashMap::new();
    let mut tops = HashMap::new();
    for _ in 0..r.word()? {
        let what = r.word()?;
        match r.byte()? {
            0 => {
                let entry = (u32::from(r.byte()?), r.half()?);
                if r.byte()? == 0 {
                    from.insert(what, entry);
                }
            }
            1 => {
                from.insert(what, (u32::from(r.byte()?), r.half()?));
            }
            2 => {
                r.take(4)?;
            }
            3 => {
                r.take(2)?;
            }
            4 => {
                tops.insert(what, (u32::from(r.byte()?), r.word()?));
            }
            5 => {
                r.take(5)?;
            }
            6 | 7 => {}
            8 => {
                r.take(17)?;
            }
            9 => {
                r.byte()?;
            }
            _ => return None,
        }
    }
    let mut fixed = HashMap::new();
    for _ in 0..r.byte()? {
        let slot = r.byte()? & 127;
        fixed.insert(r.word()?, slot);
    }
    for (what, written, raw, at, shift) in views {
        let Some(at) = at else { continue };
        if let Some(&entry) = from.get(&what) {
            map.views.entry(entry).or_default().push(Seen { at, shift, fixed: fixed.get(&what).copied(), raw, written });
        } else if let Some(&entry) = tops.get(&what) {
            map.tops.insert(entry, at);
        }
    }
    Some((hash, code, map))
}
/// Every entry of a store that is for one of those passes. Later rows of its index stand for earlier ones.
fn store(folder: &Path, wanted: &dyn Fn(u64) -> bool) -> Option<Vec<(u64, u64, Map)>> {
    const HEAD: usize = 52;
    const ROW: usize = 52;
    let index = std::fs::read(folder.join("shaders.index")).ok()?;
    let data = std::fs::File::open(folder.join("shaders.data")).ok()?;
    let mut rows = HashMap::new();
    for row in index.get(HEAD..)?.chunks_exact(ROW) {
        let mut r = Bytes(&row[32..]);
        rows.insert(&row[..32], (r.long()?, r.word()?));
    }
    let mut found = Vec::new();
    for (at, n) in rows.into_values().filter(|r| r.1 != u32::MAX && r.1 as usize > HASH_AT + 12) {
        let mut head = [0u8; HASH_AT + 8];
        if data.seek_read(&mut head, at + 48).ok()? != head.len() || &head[32..36] != FORMAT || !wanted(Bytes(&head[HASH_AT..]).long()?) {
            continue;
        }
        let mut entry = vec![0; n as usize];
        let mut have = 0;
        while have < entry.len() {
            match data.seek_read(&mut entry[have..], at + 48 + have as u64) {
                Ok(k) if k > 0 => have += k,
                _ => break,
            }
        }
        if have == entry.len() && let Some((hash, code, map)) = read(&entry) {
            found.push((hash, crate::names::program(code), map));
        }
    }
    Some(found)
}
fn stores() -> Vec<PathBuf> {
    // What was made ready before the first start, and what was added while it ran.
    let mut all: Vec<PathBuf> = crate::maps::roots().iter().flat_map(|c| [c.join("baked").join("shaders"), c.join("shaders")]).filter(|d| d.join("shaders.index").is_file()).collect();
    all.dedup();
    all
}
/// By the title's program and the build's.
type Known = Vec<(u64, u64, Arc<Map>)>;
fn known(hash: &str, code: &[u8]) -> Option<Arc<Map>> {
    static KNOWN: Mutex<(Known, u32)> = Mutex::new((Vec::new(), 0));
    let title = u64::from_str_radix(hash, 16).ok()?;
    let program = crate::names::program(code);
    let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some((_, _, map)) = all.0.iter().find(|(h, p, _)| *h == title && *p == program) {
            return Some(map.clone());
        }
        // (A program made while the game runs is added to the store after: it is read again, a few times.)
        if all.1 >= 8 {
            break;
        }
        all.1 += 1;
        let start = std::time::Instant::now();
        for folder in stores() {
            let found = store(&folder, &|h| crate::part::wants(&format!("{h:016x}")).is_some()).unwrap_or_default();
            tracing::info!(programs = found.len(), ms = start.elapsed().as_millis() as u64, "read from the build's store of shaders");
            for (h, p, map) in found {
                if !all.0.iter().any(|k| k.0 == h && k.1 == p) {
                    all.0.push((h, p, Arc::new(map)));
                }
            }
        }
        if !all.0.is_empty() && all.1 > 1 {
            break;
        }
    }
    // Not that very program: what all that are known of this pass agree on.
    let mut of = all.0.iter().filter(|k| k.0 == title);
    let first = of.next()?.2.clone();
    let same = of.all(|k| k.2 == first);
    tracing::info!(hash, program = format!("{program:016x}"), same, "a program that is not in the store");
    same.then_some(first)
}

// ----------------------------------------------------------- a pass of its own
/// A pass of the title's in such a build: what each argument of ours is there.
pub struct Numbered {
    map: Arc<Map>,
    gives: Vec<Give>,
    /// How far into its view a buffer of the title's begins, in bytes: `starts` in `starts.hlsli`. (Small ones may
    /// lie side by side in one large view.)
    shifts: Vec<(usize, Place)>,
    /// So many words of the block are read.
    long: usize,
    /// It goes by the table of the materials, of which others say more (`learn`).
    materials: bool,
}
#[derive(Clone, Copy)]
enum Give {
    Constants(u32),
    View(Seen),
}
/// The registers that any of ours reads: a root signature has only so much room.
const READ: [(u8, &[u32]); 4] = [
    (b'b', &[128, 129, 130, 131, 134]),
    (b't', &[128, 129, 130, 131]),
    (b'T', &[0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 22, 33]),
    (b'U', &[0, 1, 2, 3, 4, 5, 6, 7, 10]),
];
/// Where ours look for the shift of a buffer: the pass, the register, and which it is there.
const SHIFTS: [(&str, u8, u32, usize); 28] = [
    ("2dc364df5d3278b8", b't', 128, 0),
    ("2dc364df5d3278b8", b't', 129, 1),
    ("2dc364df5d3278b8", b't', 130, 2),
    ("2dc364df5d3278b8", b't', 131, 3),
    ("940c2635dc1312f4", b't', 128, 0),
    ("940c2635dc1312f4", b't', 129, 1),
    ("940c2635dc1312f4", b't', 130, 2),
    ("940c2635dc1312f4", b't', 131, 3),
    ("a53a7977fe762268", b't', 128, 0),
    ("a53a7977fe762268", b't', 130, 2),
    ("a53a7977fe762268", b't', 131, 3),
    ("a53a7977fe762268", b'T', 3, 12),
    ("a53a7977fe762268", b'T', 2, 13),
    ("a53a7977fe762268", b'T', 0, 15),
    ("a53a7977fe762268", b'T', 1, 14),
    ("307e048e4cdd99d4", b'T', 0, 15),
    ("b538852f58c99307", b'U', 0, 11),
    ("2cc4c197ee29e291", b'U', 0, 15),
    ("2cc4c197ee29e291", b'U', 1, 14),
    ("9c15f00bc28065f6", b't', 128, 0),
    ("9c15f00bc28065f6", b'T', 0, 15),
    ("9c15f00bc28065f6", b'T', 2, 14),
    ("34992f2b65a789a5", b't', 128, 0),
    ("34992f2b65a789a5", b't', 129, 1),
    ("9a33a94e28209a2f", b't', 128, 0),
    ("9a33a94e28209a2f", b't', 129, 1),
    ("a14c1da4be7b9837", b'U', 0, 15),
    ("a14c1da4be7b9837", b'U', 1, 14),
];
/// The title's tables in our small list: so many entries of the first, then the second.
const FIRST: usize = 192;
const LISTED: usize = 256;
/// Is this the root signature of such a build?
pub fn is(params: &[Param]) -> bool {
    let at = |i: u32, kind, register, words| params.get(i as usize).is_some_and(|p| p.kind == kind && p.register == register && p.space == 0 && p.words == words);
    at(0, D3D12_ROOT_PARAMETER_TYPE_CBV, 0, 2) && at(3, D3D12_ROOT_PARAMETER_TYPE_CBV, 3, 2) && at(WORDS, D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS, 4, 12) && at(BLOCK, D3D12_ROOT_PARAMETER_TYPE_CBV, 5, 2)
}
/// This build is one of that kind.
static HERE: AtomicBool = AtomicBool::new(false);
#[inline]
pub fn here() -> bool {
    HERE.load(Relaxed)
}
/// The host's own passes that write the instances of a top level, by their root signatures.
static WRITES: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];
/// The host made a root signature.
pub fn root_made(root: usize, bytes: &[u8]) {
    let Some(params) = root::read(bytes) else { return };
    if is(&params) && !HERE.swap(true, Relaxed) {
        tracing::info!("this build finds the title's views by number");
    }
    let kinds: Vec<_> = params.iter().map(|p| p.kind).collect();
    let (read, write) = (D3D12_ROOT_PARAMETER_TYPE_SRV, D3D12_ROOT_PARAMETER_TYPE_UAV);
    let writes = kinds == [D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS, read, read, read, write, write, write] && matches!(params[0].words, 4 | 6);
    // (What is made at an address later takes its place.)
    let known = WRITES.iter().find(|w| w.load(Relaxed) == root);
    match (writes, known) {
        (true, None) => {
            if let Some(free) = WRITES.iter().find(|w| w.load(Relaxed) == 0) {
                free.store(root, Relaxed);
            }
        }
        (false, Some(one)) => one.store(0, Relaxed),
        _ => {}
    }
}
/// A dispatch of the host's that is no pass of the title's we know: is it the one that writes instances?
#[inline]
pub fn seen(state: &State) {
    if here() && state.root != 0 && WRITES.iter().any(|w| w.load(Relaxed) == state.root) && let (Some(descriptions), Some(array)) = (state.argument(4, Kind::Uav), state.argument(6, Kind::Uav)) {
        crate::rt::arrays(descriptions, array);
    }
}
/// What the title's own programs of one table say of it. A program's map names only what that program reads, and the
/// one that ours stand on for the materials reads neither paint nor cloths: ours found empty views there, and all
/// vehicles came out in the first colour of the title's palette, a green.
pub const MATERIALS: &str = "32738648a576fea0";
const TOLD: [usize; 10] = [22, 31, 38, 43, 44, 45, 61, 72, 80, 93];
/// For each of those its number, how far into the view it begins (all ones: the build's own table has that), and in
/// which picture it was said last.
static SAID: [(AtomicU64, AtomicU64); TOLD.len()] = [const { (AtomicU64::new(u64::MAX), AtomicU64::new(0)) }; TOLD.len()];
/// A number that is not said again is no longer ours to use: what lies there may be gone.
const FRESH: u64 = 4;
/// The map of one of those programs.
pub fn kin(hash: &str, code: &[u8]) -> Option<Arc<Map>> {
    known(hash, code)
}
/// The host dispatches one of them: what it names of that table, once in each picture.
pub fn learn(map: &Map, state: &State) {
    let now = crate::ngx::PICTURES.load(Relaxed);
    let new: Vec<_> = TOLD
        .iter()
        .zip(&SAID)
        .filter(|(_, said)| said.1.load(Relaxed) != now || said.0.load(Relaxed) == u64::MAX)
        .filter_map(|(&entry, said)| Some((said, map.listed((0, entry as u32))?)))
        .collect();
    if new.is_empty() {
        return;
    }
    let places = new.iter().flat_map(|(_, seen)| [Some(seen.at), seen.shift]).flatten();
    let long = places.map(|p| if let Place::Block(i) = p { i as usize + 1 } else { 0 }).max().unwrap_or(0);
    if long > BLOCK_MOST || (long != 0 && state.argument(BLOCK, Kind::Cbv).is_none_or(|a| a == 0)) {
        return;
    }
    let Some(numbers) = Now::of(state, 0, long) else { return };
    for (said, seen) in new {
        let number = numbers.number(seen.at);
        if number != 0 && number < NOTHING {
            let shift = seen.shift.map_or(u32::MAX, |s| numbers.number(s));
            said.0.store(u64::from(number) | u64::from(shift) << 32, Relaxed);
            said.1.store(now, Relaxed);
        }
    }
}
/// What is known now of an entry of that table.
fn said(entry: usize) -> Option<(u32, u32)> {
    let one = &SAID[TOLD.iter().position(|&e| e == entry)?];
    let (what, when) = (one.0.load(Relaxed), one.1.load(Relaxed));
    (what != u64::MAX && crate::ngx::PICTURES.load(Relaxed).saturating_sub(when) <= FRESH).then_some((what as u32, (what >> 32) as u32))
}
type Made = (Numbered, Vec<Param>, Vec<u8>, u32);
/// The pass in our terms: its numbers, our root signature for it, and the number of the last argument in that.
pub fn pass(hash: &str, code: &[u8], want: &Entries) -> Result<Made, String> {
    laid(hash, known(hash, code).ok_or("is not in the build's store of shaders")?, want)
}
fn laid(hash: &str, map: Arc<Map>, want: &Entries) -> Result<Made, String> {
    let (mut gives, mut params, mut shifts) = (Vec::new(), Vec::new(), Vec::new());
    let one = |class: u8, register: u32, space: u32| {
        let range = if class == b'U' { D3D12_DESCRIPTOR_RANGE_TYPE_UAV } else { D3D12_DESCRIPTOR_RANGE_TYPE_SRV };
        Param { kind: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, register, space, words: 1, ranges: vec![(range, register, 1, space)] }
    };
    let view = |kind, register, space| Param { kind, register, space, words: 2, ranges: Vec::new() };
    params.push(view(D3D12_ROOT_PARAMETER_TYPE_CBV, 0, 0));
    params.push(view(D3D12_ROOT_PARAMETER_TYPE_SRV, 252, SPACE));
    params.push(view(D3D12_ROOT_PARAMETER_TYPE_SRV, 253, SPACE));
    for (class, registers) in READ {
        for &register in registers {
            let Some(&entry) = want.get(&(class, register)) else { continue };
            if class == b'b' {
                if let Some(&number) = map.constants.get(&entry) {
                    gives.push(Give::Constants(number));
                    params.push(view(D3D12_ROOT_PARAMETER_TYPE_CBV, register, SPACE));
                }
            } else if let Some(seen) = map.seen(entry, class == b'U') {
                gives.push(Give::View(seen));
                params.push(one(class, register, if class == b't' { SPACE } else { TABLES }));
                if let (Some(shift), Some(&(.., which))) = (seen.shift, SHIFTS.iter().find(|s| s.0 == hash && s.1 == class && s.2 == register)) {
                    shifts.push((which, shift));
                }
            }
        }
    }
    let number = params.len() as u32;
    params.push(view(D3D12_ROOT_PARAMETER_TYPE_UAV, root::REGISTER, SPACE));
    let bytes = written(&params)?;
    params.pop();
    let places = map.views.values().flatten().flat_map(|s| [Some(s.at), s.shift]).flatten().chain(map.tops.values().copied());
    let long = places.filter_map(|p| if let Place::Block(i) = p { Some(i as usize + 1) } else { None }).max().unwrap_or(0);
    if long > BLOCK_MOST {
        return Err(format!("has a block of {long} numbers"));
    }
    Ok((Numbered { map, gives, shifts, long, materials: hash == MATERIALS }, params, bytes, number))
}
/// A root signature of these, as the runtime wants it.
fn written(params: &[Param]) -> Result<Vec<u8>, String> {
    let ranges: Vec<Vec<D3D12_DESCRIPTOR_RANGE1>> = params
        .iter()
        .map(|p| {
            let of = |r: &(D3D12_DESCRIPTOR_RANGE_TYPE, u32, u32, u32)| D3D12_DESCRIPTOR_RANGE1 {
                RangeType: r.0,
                NumDescriptors: r.2,
                BaseShaderRegister: r.1,
                RegisterSpace: r.3,
                Flags: D3D12_DESCRIPTOR_RANGE_FLAG_DESCRIPTORS_VOLATILE | D3D12_DESCRIPTOR_RANGE_FLAG_DATA_VOLATILE,
                OffsetInDescriptorsFromTableStart: 0,
            };
            p.ranges.iter().map(of).collect()
        })
        .collect();
    let made: Vec<D3D12_ROOT_PARAMETER1> = params
        .iter()
        .zip(&ranges)
        .map(|(p, r)| D3D12_ROOT_PARAMETER1 {
            ParameterType: p.kind,
            Anonymous: if p.kind == D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE {
                D3D12_ROOT_PARAMETER1_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE1 { NumDescriptorRanges: r.len() as u32, pDescriptorRanges: r.as_ptr() } }
            } else {
                D3D12_ROOT_PARAMETER1_0 { Descriptor: D3D12_ROOT_DESCRIPTOR1 { ShaderRegister: p.register, RegisterSpace: p.space, Flags: D3D12_ROOT_DESCRIPTOR_FLAG_DATA_VOLATILE } }
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        })
        .collect();
    // The title's sampler that ours use: smooth, and held at the edge.
    let smooth = D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxLOD: f32::MAX,
        ShaderRegister: 2,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        ..Default::default()
    };
    let desc = D3D12_ROOT_SIGNATURE_DESC1 { NumParameters: made.len() as u32, pParameters: made.as_ptr(), NumStaticSamplers: 1, pStaticSamplers: &smooth, Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED };
    let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC { Version: D3D_ROOT_SIGNATURE_VERSION_1_1, Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 { Desc_1_1: desc } };
    let (mut blob, mut error) = (None, None);
    // SAFETY: everything it points at is alive until the end of this function.
    unsafe {
        D3D12SerializeVersionedRootSignature(&desc, &mut blob, Some(&mut error)).map_err(|e| format!("cannot have a root signature of ours: {e}"))?;
        let blob = blob.ok_or("cannot have a root signature of ours")?;
        Ok(std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()).to_vec())
    }
}

// ------------------------------------------------------------- at each dispatch
/// The heap of views of a list: where it begins for the card and for this program.
fn heap(state: &State) -> Option<(u64, usize)> {
    static KNOWN: Mutex<Vec<(usize, Option<(u64, usize)>)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    state.heaps.iter().filter(|&&h| h != 0).find_map(|&h| {
        if let Some((_, at)) = known.iter().find(|(k, _)| *k == h) {
            return *at;
        }
        // SAFETY: the heap that the host set on a list it records now.
        let at = unsafe {
            let heap = root::borrow::<ID3D12DescriptorHeap>(h);
            (heap.GetDesc().Type == D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV).then(|| (heap.GetGPUDescriptorHandleForHeapStart().ptr, heap.GetCPUDescriptorHandleForHeapStart().ptr))
        };
        known.push((h, at));
        at
    })
}
fn step() -> usize {
    static STEP: OnceLock<usize> = OnceLock::new();
    // SAFETY: a plain query.
    *STEP.get_or_init(|| crate::host::host().map_or(32, |h| unsafe { h.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) } as usize))
}
/// The numbers of one dispatch.
struct Now<'a> {
    words: &'a [u32],
    block: [u32; BLOCK_MOST],
    /// The first place of the pass's own table of views.
    fixed: Option<u32>,
}
const BLOCK_MOST: usize = 512;
/// The block may lie in the card's own memory, where each read goes there and back: so it is copied whole, in the
/// widest reads there are for that.
/// # Safety
/// `from` lies on 16 bytes, and that many words can be read.
unsafe fn copied(from: *const u32, long: usize, to: &mut [u32; BLOCK_MOST]) {
    use std::arch::x86_64::*;
    // SAFETY: the caller's; the block is on 256 bytes and as long as a multiple of that.
    unsafe {
        _mm_mfence();
        for i in 0..long.min(BLOCK_MOST).div_ceil(4) {
            _mm_storeu_si128(to.as_mut_ptr().add(i * 4).cast(), _mm_stream_load_si128(from.add(i * 4).cast()));
        }
    }
}
impl<'a> Now<'a> {
    fn of(state: &'a State, start: u64, long: usize) -> Option<Self> {
        let mut block = [0; BLOCK_MOST];
        if long != 0 && let Some(a) = state.argument(BLOCK, Kind::Cbv).filter(|&a| a != 0) {
            // SAFETY: the block the host wrote for this dispatch, as long as the program's map says.
            unsafe { copied(mapped(a)?.cast(), long, &mut block) };
        }
        Some(Now {
            words: state.words_of(WORDS)?,
            block,
            fixed: state.argument(FIXED, Kind::Table).and_then(|t| t.checked_sub(start)).map(|t| (t / step() as u64) as u32),
        })
    }
    fn number(&self, at: Place) -> u32 {
        match at {
            Place::Word(i) => self.words.get(usize::from(i)).copied().unwrap_or(0),
            Place::Block(i) => self.block.get(i as usize).copied().unwrap_or(0),
        }
    }
    fn view(&self, seen: Seen) -> u32 {
        match (seen.fixed, self.fixed) {
            (Some(slot), Some(first)) => first + u32::from(slot),
            _ => self.number(seen.at).min(NOTHING),
        }
    }
}
/// Whether what a dispatch holds can be read: it is asked before any of ours is recorded.
pub fn readable(state: &State) -> bool {
    let ready = heap(state).is_some_and(|(start, _)| Now::of(state, start, 1).is_some()) && crate::rt::shift_table().is_some() && ring().is_some();
    if !ready {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let block = state.argument(BLOCK, Kind::Cbv).map(|a| (format!("{a:x}"), mapped(a).is_some()));
            tracing::warn!(heap = heap(state).is_some(), words = state.words_of(WORDS).is_some(), ?block, shifts = crate::rt::shift_table().is_some(), "the numbers of a pass cannot be read");
        });
    }
    ready
}
impl Numbered {
    /// Our root signature for the pass is set: what it reads now.
    /// # Safety
    /// As that, on an open list of this thread, with the host's heap of views.
    pub unsafe fn give(&self, l: &ID3D12GraphicsCommandList, state: &State) {
        let Some((start, _)) = heap(state) else { return };
        let (Some(now), Some(ring), Some(shifts)) = (Now::of(state, start, self.long), ring(), crate::rt::shift_table()) else { return };
        let mut user = [0u32; 32];
        user[5] = (FIRST * 32) as u32;
        for &(which, at) in &self.shifts {
            user[16 + which] = now.number(at);
        }
        let mut list = [NOTHING; LISTED * 2];
        list[LISTED..].fill(u32::MAX);
        for (&(table, entry), _) in &self.map.views {
            let (first, room) = if table == 0 { (0, FIRST) } else { (FIRST, LISTED - FIRST) };
            if table < 2 && (entry as usize) < room && let Some(seen) = self.map.listed((table, entry)) {
                // (By its number and not by the pass's own table: that one is gone after the pass, and the table of
                // shifts goes by number.)
                list[first + entry as usize] = now.number(seen.at).min(NOTHING);
                if let Some(shift) = seen.shift {
                    list[LISTED + first + entry as usize] = now.number(shift);
                }
            }
        }
        if self.materials {
            for entry in TOLD {
                if list[entry] == NOTHING && let Some((number, shift)) = said(entry) {
                    list[entry] = number;
                    list[LISTED + entry] = shift;
                }
            }
        }
        let at = ring.put(&user, &list);
        // SAFETY: the caller's; places of that heap, and memory of ours that lives as long as the program.
        unsafe {
            l.SetComputeRootConstantBufferView(0, at);
            l.SetComputeRootShaderResourceView(1, at + 256);
            l.SetComputeRootShaderResourceView(2, shifts);
            for (i, give) in self.gives.iter().enumerate() {
                let n = 3 + i as u32;
                match *give {
                    Give::Constants(number) => {
                        if let Some(a) = state.argument(number, Kind::Cbv).filter(|&a| a != 0) {
                            l.SetComputeRootConstantBufferView(n, a);
                        } else {
                            l.SetComputeRootConstantBufferView(n, ring.zeros);
                        }
                    }
                    Give::View(seen) => l.SetComputeRootDescriptorTable(n, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: start + u64::from(now.view(seen)) * step() as u64 }),
                }
            }
        }
    }
    /// The top level that the pass's rays go through, by its entry in the title's table.
    pub fn top(&self, state: &State, entry: (u32, u32)) -> Option<u64> {
        let (start, cpu) = heap(state)?;
        let number = Now::of(state, start, self.long)?.number(*self.map.tops.get(&entry)?);
        crate::rt::top_at(cpu + number as usize * step())
    }
}
/// Memory of ours that this program writes and the card reads: a turn is far longer than the frames under way.
struct Ring {
    gpu: u64,
    cpu: usize,
    next: AtomicUsize,
    zeros: u64,
}
const ROOM: usize = 256 + LISTED * 8;
const TURN: usize = 4096;
fn ring() -> Option<&'static Ring> {
    static RING: OnceLock<Option<Ring>> = OnceLock::new();
    RING.get_or_init(|| {
        let (buffer, cpu) = crate::host::host()?.written_buffer((ROOM * TURN + 65536) as u64)?;
        // SAFETY: a live buffer, kept for the whole run; new memory is all zeros.
        let gpu = unsafe { buffer.GetGPUVirtualAddress() };
        std::mem::forget(buffer);
        Some(Ring { gpu, cpu: cpu as usize, next: AtomicUsize::new(0), zeros: gpu + (ROOM * TURN) as u64 })
    })
    .as_ref()
}
impl Ring {
    fn put(&self, user: &[u32; 32], list: &[u32; LISTED * 2]) -> u64 {
        let at = self.next.fetch_add(1, Relaxed) % TURN * ROOM;
        // SAFETY: a room of ours that no frame under way reads any more.
        unsafe {
            std::ptr::copy_nonoverlapping(user.as_ptr(), (self.cpu + at) as *mut u32, 32);
            std::ptr::copy_nonoverlapping(list.as_ptr(), (self.cpu + at + 256) as *mut u32, LISTED * 2);
        }
        self.gpu + at as u64
    }
}

// ---------------------------------------------- where the card's addresses lie here
/// Buffers of the host's that this program can read: the card's address, how long, and where.
static MAPPED: Mutex<Vec<(u64, u64, usize)>> = Mutex::new(Vec::new());
/// The one that was asked for last: nearly always the same.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The host mapped a buffer.
pub fn note_mapped(address: u64, size: u64, at: usize) {
    if address == 0 || at == 0 {
        return;
    }
    let mut all = MAPPED.lock().unwrap_or_else(|e| e.into_inner());
    if all.iter().any(|&m| m == (address, size, at)) {
        return;
    }
    all.retain(|m| m.0 + m.1 <= address || address + size <= m.0);
    all.push((address, size, at));
}
fn mapped(address: u64) -> Option<*const u8> {
    let [first, size, at] = [0, 1, 2].map(|i| LAST[i].load(Acquire));
    let all = MAPPED.lock().unwrap_or_else(|e| e.into_inner());
    let (first, _, at) = if first != 0 && (first..first + size).contains(&address) && all.contains(&(first, size, at as usize)) {
        (first, size, at as usize)
    } else {
        let one = *all.iter().find(|m| (m.0..m.0 + m.1).contains(&address))?;
        LAST[0].store(one.0, Release);
        LAST[1].store(one.1, Release);
        LAST[2].store(one.2 as u64, Release);
        one
    };
    Some((at + (address - first) as usize) as *const u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::List;

    const OURS: [(&str, &[&str]); 25] = [
        ("f22a76fcb967ee59", &["records"]),
        ("a53a7977fe762268", &["lampsBegin", "lampsMask", "lampsCopy", "sky", "clouds", "skyFine"]),
        ("a1b20bc47e3c9597", &["sunRecords"]),
        ("32738648a576fea0", &["materials"]),
        ("008f3e09ac72b1e0", &["series"]),
        ("559d9f0184e15fe3", &["nightInputs"]),
        ("191ecaed66eea3b1", &["sunInputs"]),
        ("2dc364df5d3278b8", &["gbufferFullA", "lampsSame", "begin", "paintA"]),
        ("940c2635dc1312f4", &["gbufferFullB", "lampsSame", "begin", "paintB"]),
        ("34992f2b65a789a5", &["glassInputs", "glassPut"]),
        ("9a33a94e28209a2f", &["waterBegin", "waterInputs", "waterPut"]),
        ("9c15f00bc28065f6", &["farLamps", "fogLight"]),
        ("34fb51b8a0312e82", &["putLight", "putWaves"]),
        ("f0c91b4d2578f5bf", &["matter"]),
        ("71883e40620a567a", &["putGleamG"]),
        ("dce085c07b9414b6", &["putGleamB"]),
        ("117143a278e9a631", &["wideCone"]),
        ("b538852f58c99307", &["noProbes"]),
        ("2cc4c197ee29e291", &["noTiles"]),
        ("a14c1da4be7b9837", &["noPanes"]),
        ("307e048e4cdd99d4", &["lampsNone", "lampsKnown", "lampsTaken"]),
        ("f133e35efed2a48a", &[]),
        ("39f0e9aeb156a61c", &[]),
        ("cb6adcc6da2613ff", &[]),
        ("08e50a381bf0a55d", &[]),
    ];

    /// VIPT_PACK=<a folder with shaders.data and shaders.index of a real build>: every pass that ours stand on is
    /// in it, and all of ours can be made on the root signatures they get there.
    #[test]
    #[ignore = "needs a build's store of shaders, and a card"]
    fn ours_fit_a_build_that_goes_by_number() {
        let pack = PathBuf::from(std::env::var_os("VIPT_PACK").unwrap());
        let start = std::time::Instant::now();
        let all = store(&pack, &|h| crate::part::wants(&format!("{h:016x}")).is_some()).unwrap();
        println!("{} programs in {:?}", all.len(), start.elapsed());
        // SAFETY: plain creation and queries.
        let device: ID3D12Device = unsafe {
            let mut made = None;
            D3D12CreateDevice(None, windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0, &mut made).unwrap();
            made.unwrap()
        };
        crate::host::begin(&device);
        let (mut made, mut words) = (0, 0);
        for (hash, ours) in OURS {
            let title = u64::from_str_radix(hash, 16).unwrap();
            let of: Vec<_> = all.iter().filter(|a| a.0 == title).collect();
            assert!(!of.is_empty(), "{hash} is not there");
            let Some(want) = crate::names::wanted(hash) else {
                assert!(ours.is_empty(), "{hash}");
                continue;
            };
            for (_, program, map) in of {
                let (numbers, params, bytes, number) = laid(hash, Arc::new(copy(map)), &want).unwrap();
                assert_eq!(number as usize, params.len());
                let total: u32 = params.iter().map(|p| p.words).sum::<u32>() + 2;
                words = words.max(total);
                let lost: Vec<_> = READ.iter().flat_map(|(c, r)| r.iter().map(move |r| (*c, *r))).filter(|k| want.contains_key(k)).filter(|k| root::find(&params, if k.0 == b'b' { D3D12_ROOT_PARAMETER_TYPE_CBV } else { D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE }, k.1, if k.0 < b'a' { TABLES } else { SPACE }).is_none()).map(|k| format!("{}{}", k.0 as char, k.1)).collect();
                println!("{hash} {program:016x}: {total} words, {} given, {} of the block, {} shifts, not there {lost:?}", numbers.gives.len(), numbers.long, numbers.shifts.len());
                // SAFETY: bytes the runtime wrote.
                let root: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, &bytes) }.unwrap();
                for name in ours {
                    let code = std::fs::read(format!("src/full_pt/{name}.dxil")).unwrap_or_else(|_| panic!("{name}"));
                    crate::watch::compute(&root, &code).unwrap_or_else(|e| panic!("{name} on {hash}: {e}"));
                    made += 1;
                }
            }
        }
        println!("{made} of ours made, at most {words} words, in {:?}", start.elapsed());
        let _ = List::id;
    }
    /// The same store: what ours need for paint, cloths, lights and waves is not in the map of the pass they stand
    /// on, and all of it is in those of the programs we learn it from.
    #[test]
    #[ignore = "needs a build's store of shaders"]
    fn a_build_that_goes_by_number_says_what_paint_is_made_of() {
        let pack = PathBuf::from(std::env::var_os("VIPT_PACK").unwrap());
        let of = |hash: u64| format!("{hash:016x}");
        let all = store(&pack, &|h| of(h) == MATERIALS || crate::part::kin(&of(h))).unwrap();
        let (own, kin): (Vec<_>, Vec<_>) = all.iter().partition(|a| of(a.0) == MATERIALS);
        assert!(!own.is_empty() && kin.len() >= 77, "{} and {}", own.len(), kin.len());
        for entry in TOLD {
            let told = kin.iter().filter(|a| a.2.listed((0, entry as u32)).is_some()).count();
            let has = own.iter().any(|a| a.2.listed((0, entry as u32)).is_some());
            println!("entry {entry}: in the pass's own map {has}, told by {told}");
            assert!(has || told > 0, "{entry}");
        }
        for (hash, _, map) in kin {
            assert!(TOLD.iter().any(|&e| map.listed((0, e as u32)).is_some()), "{hash:016x} tells nothing");
        }
    }
    fn copy(map: &Map) -> Map {
        Map { constants: map.constants.clone(), views: map.views.clone(), tops: map.tops.clone() }
    }
}
