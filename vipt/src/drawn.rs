//! The lamps that the title draws one by one on the picture, by programs of their own. No dispatch of the
//! title's has their lists, so they are read where it draws them, by a pass of ours just before the draw
//! (`full_pt/drawn.hlsl`), with what the host set for the draw.
use crate::list::{List, State};
use crate::root;
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering::*};
use windows::Win32::Graphics::Direct3D12::*;

/// PSPointLight, PSSpotLight, PSCapsuleLight, PSQuadLight, by the numbers that lamps of ours have.
pub const LAMPS: [&str; 4] = ["55e52a40b5d79b20", "c94c4c7b5775cc2b", "a885ba5d98ce46bf", "1407289e381df336"];
/// Which of them a pipeline of that name draws with.
pub fn wants(name: &str) -> Option<&'static str> {
    name.split(|c: char| !c.is_ascii_hexdigit()).filter(|w| w.len() == 16).find_map(|w| LAMPS.iter().find(|l| **l == w).copied())
}
pub fn kind(hash: &str) -> Option<u32> {
    LAMPS.iter().position(|l| *l == hash).map(|i| i as u32)
}

/// Root constants of the draw that are kept.
const WORDS: usize = 16;
/// Of these the one that says where the buffers begin in their views, two bits each.
const SHIFTS: usize = 12;
/// Views by address that are kept, from register 128 on.
const VIEWS: usize = 5;
const NONE: u32 = u32::MAX;
/// Where the root signature of such a draw has what ours need: the numbers of its arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Places {
    pub words: u32,
    /// `b128` and on, and `t128` and on.
    pub constants: [u32; VIEWS],
    pub views: [u32; VIEWS],
    /// Of the title's views, from `t0` on.
    pub table: u32,
}
/// What a list holds for its drawing. Kept only on a root signature that lamps are drawn with.
#[derive(Clone, Copy)]
pub struct Draw {
    pub root: usize,
    pub places: Option<&'static Places>,
    pub words: [u32; WORDS],
    pub constants: [u64; VIEWS],
    pub views: [u64; VIEWS],
    pub table: u64,
}
impl Draw {
    pub const NONE: Draw = Draw { root: 0, places: None, words: [0; WORDS], constants: [0; VIEWS], views: [0; VIEWS], table: 0 };
    /// The same root signature set again leaves its arguments; another takes them away.
    #[inline]
    pub fn root(&mut self, root: usize) {
        if self.root != root {
            *self = Draw { root, places: places(root), ..Draw::NONE };
        }
    }
    #[inline]
    pub fn words(&mut self, number: u32, from: &[u32], at: u32) {
        if self.places.is_some_and(|p| p.words == number) {
            for (to, v) in self.words.iter_mut().skip(at as usize).zip(from) {
                *to = *v;
            }
        }
    }
    #[inline]
    pub fn table(&mut self, number: u32, at: u64) {
        if self.places.is_some_and(|p| p.table == number) {
            self.table = at;
        }
    }
    #[inline]
    pub fn view(&mut self, number: u32, at: u64) {
        if let Some(i) = self.places.and_then(|p| p.views.iter().position(|v| *v == number)) {
            self.views[i] = at;
        }
    }
    #[inline]
    pub fn constants(&mut self, number: u32, at: u64) {
        if let Some(i) = self.places.and_then(|p| p.constants.iter().position(|v| *v == number)) {
            self.constants[i] = at;
        }
    }
    /// What `lampsDrawn` is given: which lamp of the list is the first, how many of the title's pictures of
    /// colours there are, its views, and its constants.
    pub fn given(&self, kind: u32, many: u32) -> Option<Given> {
        let (first, count) = (self.constants[if kind == 0 { 2 } else { 3 }], self.views[1]);
        let shift = |by: u32| (self.words[SHIFTS] >> by) & 12;
        (first != 0 && count != 0 && self.table != 0).then(|| Given { first, count, table: self.table, words: [many, kind, shift(28), shift(26), self.words[SHIFTS] & 12] })
    }
}
#[derive(Debug, PartialEq)]
pub struct Given {
    pub first: u64,
    pub count: u64,
    pub table: u64,
    pub words: [u32; 5],
}

/// The root signatures that lamps were drawn with, by address, each learned at its first such draw.
static ROOTS: [(AtomicUsize, AtomicPtr<Places>); 32] = [const { (AtomicUsize::new(0), AtomicPtr::new(std::ptr::null_mut())) }; 32];
#[inline]
fn places(root: usize) -> Option<&'static Places> {
    for (who, what) in &ROOTS {
        match who.load(Acquire) {
            0 => return None,
            // SAFETY: written before the address beside it, and never freed.
            w if w == root => return unsafe { what.load(Acquire).as_ref() },
            _ => {}
        }
    }
    None
}
#[cold]
fn learn(root: usize, hash: &str) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((who, what)) = ROOTS.iter().find(|(who, _)| [0, root].contains(&who.load(Acquire))) else { return };
    if who.load(Acquire) == root {
        return;
    }
    let bytes = root::bytes(root);
    let made = bytes.as_ref().and_then(|b| of(b));
    let laid = if made.is_none() { bytes.and_then(|b| told(&b)) } else { None };
    tracing::info!(hash, ?made, ?laid, "how lamps are drawn");
    // (Kept as known where it cannot be read, too: it is asked for once.)
    what.store(made.map_or(std::ptr::null_mut(), |m| Box::into_raw(Box::new(m))), Release);
    who.store(root, Release);
}
/// A root signature was made at that address: what was known of the one before is of no use.
pub fn root_made(root: usize) {
    if ROOTS.iter().any(|(who, _)| who.load(Relaxed) == root) {
        for (who, what) in &ROOTS {
            if who.load(Acquire) == root {
                what.store(std::ptr::null_mut(), Release);
                who.store(1, Release);
            }
        }
    }
}
/// The arguments of the program that shades, as VODKA lays them out for these four (its views are numbered as
/// in `drawn.hlsl`). Another way is not guessed: those lamps are then missing from our rays, as before.
pub fn of(bytes: &[u8]) -> Option<Places> {
    root::with(bytes, |params| {
        let number = |f: &dyn Fn(&D3D12_ROOT_PARAMETER1) -> bool| {
            params.iter().position(|p| matches!(p.ShaderVisibility, D3D12_SHADER_VISIBILITY_PIXEL | D3D12_SHADER_VISIBILITY_ALL) && f(p)).map_or(NONE, |i| i as u32)
        };
        // SAFETY: each is read as what its kind says it is.
        let view = |kind: D3D12_ROOT_PARAMETER_TYPE| {
            std::array::from_fn(|i| {
                number(&|p| p.ParameterType == kind && unsafe { (p.Anonymous.Descriptor.ShaderRegister, p.Anonymous.Descriptor.RegisterSpace) } == (128 + i as u32, root::SPACE))
            })
        };
        let made = Places {
            words: number(&|p| {
                p.ParameterType == D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS && {
                    let c = unsafe { p.Anonymous.Constants };
                    (c.ShaderRegister, c.RegisterSpace) == (0, 0) && c.Num32BitValues as usize > SHIFTS
                }
            }),
            constants: view(D3D12_ROOT_PARAMETER_TYPE_CBV),
            views: view(D3D12_ROOT_PARAMETER_TYPE_SRV),
            table: number(&|p| {
                p.ParameterType == D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE && {
                    let t = unsafe { p.Anonymous.DescriptorTable };
                    t.NumDescriptorRanges == 1 && {
                        let r = unsafe { *t.pDescriptorRanges };
                        (r.RangeType, r.BaseShaderRegister, r.RegisterSpace) == (D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 0, root::TABLES) && matches!(r.NumDescriptors, 21 | 22)
                    }
                }
            }),
        };
        let whole = made.words != NONE && made.table != NONE && !made.constants.contains(&NONE) && !made.views[..4].contains(&NONE);
        whole.then_some(made)
    })?
}
/// For the log, where that is not how it is laid out.
fn told(bytes: &[u8]) -> Option<String> {
    root::with(bytes, |params| {
        let one = |p: &D3D12_ROOT_PARAMETER1| {
            // SAFETY: as above.
            unsafe {
                let at = match p.ParameterType {
                    D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS => { let c = p.Anonymous.Constants; format!("w{}_{}x{}", c.ShaderRegister, c.RegisterSpace, c.Num32BitValues) }
                    D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE => {
                        let t = p.Anonymous.DescriptorTable;
                        let ranges = if t.NumDescriptorRanges == 0 { &[][..] } else { std::slice::from_raw_parts(t.pDescriptorRanges, t.NumDescriptorRanges as usize) };
                        ranges.iter().map(|r| format!("T{}:{}_{}x{}", r.RangeType.0, r.BaseShaderRegister, r.RegisterSpace, r.NumDescriptors)).collect::<Vec<_>>().join("+")
                    }
                    kind => { let d = p.Anonymous.Descriptor; format!("{}{}_{}", ["", "", "b", "t", "u"].get(kind.0 as usize).unwrap_or(&"?"), d.ShaderRegister, d.RegisterSpace) }
                };
                format!("{at}@{}", p.ShaderVisibility.0)
            }
        };
        params.iter().map(one).collect::<Vec<_>>().join(" ")
    })
}

/// How many lamps were drawn, by kind, since this was last asked, and draws whose lamps ours do not know.
pub static MANY: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
/// The host is about to draw `many` lamps with the pipeline that is set.
#[cold]
pub fn drawn(list: &List, s: &State, hash: &'static str, many: u32) {
    let Some(kind) = kind(hash) else { return };
    let missed = || _ = MANY[4].fetch_add(1, Relaxed);
    let Some(_) = s.draw.places else {
        learn(s.draw.root, hash);
        return missed();
    };
    let Some(given) = s.draw.given(kind, many).filter(|_| (1..=65536).contains(&many) && !s.compute) else { return missed() };
    MANY[kind as usize].fetch_add(many, Relaxed);
    crate::full_pt::lamps_drawn(list, &given);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lamps_are_known_by_the_program_that_shades() {
        assert_eq!(wants("[vertex 5d3a25d932263bb7, pixel c94c4c7b5775cc2b]").and_then(kind), Some(1));
        assert_eq!(wants("[vertex dfafaf385b2f94e8, pixel 06295fb1d1aefb78]"), None);
        assert_eq!(kind("34fb51b8a0312e82"), None);
    }
    #[test]
    fn another_root_signature_takes_the_arguments_away() {
        static AT: Places = Places { words: 3, constants: [5, 6, 7, 8, 9], views: [10, 11, 12, 13, NONE], table: 4 };
        let mut d = Draw { root: 0x100, places: Some(&AT), ..Draw::NONE };
        d.words(3, &[7, 0x9000_0004], 11);
        d.words(1, &[9], 0);
        d.table(4, 50);
        d.constants(7, 70);
        d.constants(8, 80);
        assert_eq!(d.given(0, 2), None);
        d.view(11, 60);
        // (Of the list the two highest bits, of the pictures the next two; the count has the second two.)
        assert_eq!(d.given(0, 2), Some(Given { first: 70, count: 60, table: 50, words: [2, 0, 8, 4, 4] }));
        assert_eq!(d.given(3, 1).map(|g| g.first), Some(80));
        d.root(0x100);
        assert_eq!(d.table, 50);
        d.root(0x200);
        assert!(d.places.is_none() && d.table == 0);
    }
}
