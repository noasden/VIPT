//! What each command list of the host holds for its compute work: heaps, root signature, arguments,
//! pipeline. Passes of ours change some of it between two dispatches of the title's; the host, which
//! remembers what it set, is not told, so all of it is put back ([`List::restore`]).
use crate::hook::This;
use crate::root::{Pass, borrow};
use std::cell::{Cell, UnsafeCell};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
use windows::Win32::Graphics::Direct3D12::*;

/// A root signature has 64 words at most, so no more arguments than that.
pub const MOST: usize = 64;
/// Of constants the host has one argument, or two.
const GROUPS: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    None,
    Table,
    Cbv,
    Srv,
    Uav,
    Constants,
}

/// Where the host is in a dispatch that it makes in several parts. A list of more groups than one dispatch may
/// have goes out as some, one right after another, with a root constant that says how many groups came before:
/// 0 for the first part, and 0 again after the last. What ours do around such a pass they do once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// Nothing that a part could follow.
    None,
    /// The pass was dispatched. "waits": ours that come after it were left for after the last part.
    Made { waits: bool },
    /// The next dispatch is a further part, by the constant of that argument at that word.
    Next(u32, u32),
    /// A further part was dispatched.
    More(u32, u32),
}
/// The most groups that a dispatch may have one way, and so that a part has.
const PART: u32 = D3D12_CS_DISPATCH_MAX_THREAD_GROUPS_PER_DIMENSION;

pub struct State {
    /// Another number each time the list is recorded anew.
    pub serial: u64,
    /// Of the compute kind, or the one that also draws.
    pub compute: bool,
    pub heaps: [usize; 2],
    pub root: usize,
    pub pipeline: usize,
    /// The pass of the title's that `pipeline` is, if it is one we take part in.
    pub pass: Option<&'static Pass>,
    kinds: [Kind; MOST],
    /// An address, or for constants which of `words`.
    values: [u64; MOST],
    /// How many arguments may be set, for a short way through them.
    many: usize,
    /// Root constants, and which of them were set, a bit each.
    words: [([u32; MOST], u64); GROUPS],
    groups: usize,
    /// Something was set that is not kept here: nothing of ours is recorded then.
    lost: bool,
    pub part: Part,
    /// For its drawing: only what lamps are drawn with.
    pub draw: crate::drawn::Draw,
    /// What the title's pass had that ours went behind last, until the title goes on ([`once_more`]).
    held: Option<Box<State>>,
    /// Since then the host has set views of its own, for a pass of its own.
    own: bool,
}
impl State {
    const fn new() -> Self {
        State {
            serial: 0,
            compute: false,
            heaps: [0; 2],
            root: 0,
            pipeline: 0,
            pass: None,
            kinds: [Kind::None; MOST],
            values: [0; MOST],
            many: 0,
            words: [([0; MOST], 0); GROUPS],
            groups: 0,
            lost: false,
            part: Part::None,
            draw: crate::drawn::Draw::NONE,
            held: None,
            own: false,
        }
    }
    /// The list was reset: it holds nothing but this pipeline.
    pub fn begin(&mut self, compute: bool, pipeline: usize) {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        self.serial = SERIAL.fetch_add(1, Relaxed) + 1;
        self.compute = compute;
        self.heaps = [0; 2];
        self.root = 0;
        self.lost = false;
        self.held = None;
        self.draw = crate::drawn::Draw::NONE;
        self.clear();
        self.pipeline(pipeline);
    }
    #[inline]
    pub fn pipeline(&mut self, pipeline: usize) {
        if self.part != Part::None {
            // It was in parts before, and is not any more: the next goes as one again.
            if let (Part::Made { waits: true }, Some(pass)) = (self.part, self.pass) {
                pass.parts.store(false, Relaxed);
            }
            self.part = Part::None;
        }
        if !self.own && self.held.as_ref().is_some_and(|h| h.pipeline != pipeline) && !crate::root::nameless(pipeline) {
            self.held = None; // the title goes on
        }
        if self.pipeline != pipeline || self.pass.is_none() {
            self.pipeline = pipeline;
            self.pass = crate::root::pass(pipeline);
        }
    }
    /// The host set the heaps of views: some of its own, or the title's again, that goes on then.
    #[inline]
    pub fn set_heaps(&mut self, heaps: [usize; 2]) {
        self.heaps = heaps;
        if let Some(held) = &self.held {
            self.own = !heaps.iter().any(|h| *h != 0 && held.heaps.contains(h));
            if !self.own {
                self.held = None;
            }
        }
    }
    /// Ours went behind the title's pass, and the host may yet write over them: all that pass had is kept.
    pub fn hold(&mut self) {
        let State { serial, compute, heaps, root, pipeline, pass, kinds, values, many, words, groups, .. } = *self;
        self.held = Some(Box::new(State { serial, compute, heaps, root, pipeline, pass, kinds, values, many, words, groups, ..State::new() }));
        self.own = false;
    }
    fn clear(&mut self) {
        self.kinds[..self.many].fill(Kind::None);
        self.many = 0;
        self.groups = 0;
    }
    /// The same root signature set again leaves its arguments; another takes them away.
    #[inline]
    pub fn root(&mut self, root: usize) {
        if self.root != root {
            self.root = root;
            self.lost = false;
            self.clear();
        }
    }
    #[inline]
    pub fn set(&mut self, number: u32, kind: Kind, value: u64) {
        let i = number as usize;
        if i < MOST {
            self.kinds[i] = kind;
            self.values[i] = value;
            self.many = self.many.max(i + 1);
        }
    }
    /// The host set one root constant. True where that says that the last part was before it.
    #[inline]
    pub fn told(&mut self, number: u32, value: u32, at: u32) -> bool {
        let same = match self.part {
            Part::None | Part::Next(..) => return false,
            Part::Made { .. } => true,
            Part::More(n, a) => (n, a) == (number, at),
        };
        if same && value != 0 && value % PART == 0 {
            self.part = Part::Next(number, at);
        } else if same && value == 0 && self.part != (Part::Made { waits: false }) {
            self.part = Part::None;
            return true;
        }
        false
    }
    pub fn constants(&mut self, number: u32, from: &[u32], at: u32) {
        let (i, at) = (number as usize, at as usize);
        if i >= MOST || at + from.len() > MOST || from.is_empty() {
            self.lost = true;
            return;
        }
        let group = if self.kinds[i] == Kind::Constants {
            self.values[i] as usize
        } else if self.groups < GROUPS {
            self.words[self.groups].1 = 0;
            self.groups += 1;
            self.groups - 1
        } else {
            self.lost = true;
            return;
        };
        let (words, set) = &mut self.words[group];
        words[at..at + from.len()].copy_from_slice(from);
        *set |= (u64::MAX >> (64 - from.len())) << at;
        self.set(number, Kind::Constants, group as u64);
    }
    /// The argument of that number, if it is of that kind and set.
    pub fn argument(&self, number: u32, kind: Kind) -> Option<u64> {
        (self.kinds.get(number as usize) == Some(&kind)).then(|| self.values[number as usize])
    }
    /// The root constants of that argument.
    pub fn words_of(&self, number: u32) -> Option<&[u32]> {
        self.argument(number, Kind::Constants).map(|g| &self.words[g as usize].0[..])
    }
    pub fn whole(&self) -> bool {
        !self.lost && self.root != 0
    }
    /// The heaps of views again.
    /// # Safety
    /// They are what the host itself set on this list.
    unsafe fn give_heaps(&self, l: &ID3D12GraphicsCommandList) {
        // SAFETY: the caller's; the host keeps them for the list.
        unsafe {
            let heaps: Vec<_> = self.heaps.iter().filter(|h| **h != 0).map(|&h| Some((*borrow::<ID3D12DescriptorHeap>(h)).clone())).collect();
            l.SetDescriptorHeaps(&heaps);
        }
    }
    /// All arguments again, on the root signature that is set now.
    /// # Safety
    /// That one has these arguments at the same numbers.
    unsafe fn give(&self, l: &ID3D12GraphicsCommandList) {
        for (i, (&kind, &value)) in self.kinds.iter().zip(&self.values).take(self.many).enumerate() {
            let n = i as u32;
            // SAFETY: what the host itself set on this list, all of it held by the host for it.
            unsafe {
                match kind {
                    Kind::None => {}
                    Kind::Table => l.SetComputeRootDescriptorTable(n, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: value }),
                    Kind::Cbv => l.SetComputeRootConstantBufferView(n, value),
                    Kind::Srv => l.SetComputeRootShaderResourceView(n, value),
                    Kind::Uav => l.SetComputeRootUnorderedAccessView(n, value),
                    Kind::Constants => {
                        let (words, set) = &self.words[value as usize];
                        for (at, many) in runs(*set) {
                            l.SetComputeRoot32BitConstants(n, many, words[at as usize..].as_ptr().cast(), at);
                        }
                    }
                }
            }
        }
    }
}
/// The runs of ones in a word: where each begins, and how long it is.
fn runs(mut set: u64) -> impl Iterator<Item = (u32, u32)> {
    std::iter::from_fn(move || {
        if set == 0 {
            return None;
        }
        let at = set.trailing_zeros();
        let many = (!(set >> at)).trailing_zeros().min(64 - at);
        set &= !((u64::MAX >> (64 - many)) << at);
        Some((at, many))
    })
}

/// One place for each list, found by its address. The host keeps its lists for reuse, some hundreds.
struct Place {
    list: AtomicUsize,
    state: UnsafeCell<State>,
    old: UnsafeCell<Old>,
}
/// How many methods of a list are watched, and what they led to before.
pub const METHODS: usize = 21;
struct Old {
    to: [usize; METHODS],
    table: usize,
}
// SAFETY: a command list is recorded by one thread at a time (a rule of Direct3D 12 that its caller keeps),
// and only that thread asks for the list's place.
unsafe impl Sync for Place {}
const PLACES: usize = 4096;
static ALL: [Place; PLACES] = [const { Place { list: AtomicUsize::new(0), state: UnsafeCell::new(State::new()), old: UnsafeCell::new(Old { to: [0; METHODS], table: 0 }) } }; PLACES];

thread_local! {
    /// The list this thread asked for last.
    static LAST: Cell<(usize, Option<&'static Place>)> = const { Cell::new((0, None)) };
    /// Whether what is recorded now is ours: the hooks let it through as it is.
    static OURS: Cell<bool> = const { Cell::new(false) };
}
#[inline]
pub fn ours() -> bool {
    OURS.get()
}
/// What is recorded until this ends is ours.
pub struct Ours(bool);
impl Ours {
    pub fn begin() -> Ours {
        Ours(OURS.replace(true))
    }
}
impl Drop for Ours {
    fn drop(&mut self) {
        OURS.set(self.0);
    }
}

/// What the list holds. None where more lists are alive than there are places.
/// # Safety
/// Called while recording into `list`, and what it gives is used before the next call for it.
#[inline]
pub unsafe fn state<'a>(list: This) -> Option<&'a mut State> {
    // SAFETY: the caller's.
    place(list).map(|p| unsafe { &mut *p.state.get() })
}
#[inline]
fn place(list: This) -> Option<&'static Place> {
    let (last, at) = LAST.get();
    if last == list as usize { at } else { find(list) }
}
/// The list was opened: its methods lead to ours from now on. False where it cannot be watched.
/// # Safety
/// As [`crate::hook::adopt`].
pub unsafe fn adopt(list: This, mine: &[(usize, usize); METHODS]) -> bool {
    // SAFETY: the caller's.
    place(list).is_some_and(|p| unsafe {
        let old = &mut *p.old.get();
        crate::hook::adopt(list, mine, &mut old.to, &mut old.table)
    })
}
/// What a watched method of a list leads to without us.
pub struct Methods;
impl Methods {
    #[inline]
    pub fn old(&self, list: This, method: usize) -> usize {
        // SAFETY: only a list that has a place was changed to come here, on the thread that records into it.
        place(list).map_or(0, |p| unsafe { (*p.old.get()).to[method] })
    }
}
#[cold]
fn find(list: This) -> Option<&'static Place> {
    let me = list as usize;
    let first = (me >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52;
    for i in 0..256 {
        let place = &ALL[(first + i) % PLACES];
        let mut who = place.list.load(Acquire);
        if who == 0 {
            who = place.list.compare_exchange(0, me, AcqRel, Acquire).map_or_else(|now| now, |_| me);
        }
        if who == me {
            LAST.set((me, Some(place)));
            return Some(place);
        }
    }
    None
}

/// A list of the host's while passes of ours are recorded into it. The title's state is back when it ends.
pub struct List<'a> {
    pub list: std::mem::ManuallyDrop<ID3D12GraphicsCommandList>,
    pub state: &'a State,
    /// Another root signature, or only another pipeline, is set now.
    changed: Cell<Changed>,
    /// What went in goes in once more if the host writes over it.
    pub again: Cell<bool>,
    _ours: Ours,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Changed {
    No,
    /// To the host's with our argument, all set.
    Wide(usize),
    Root,
}
impl<'a> List<'a> {
    /// # Safety
    /// `list` is open and recorded by this thread; `state` is its own.
    pub unsafe fn new(list: This, state: &'a State) -> Self {
        // SAFETY: the caller's; no reference is taken or given back.
        List { list: unsafe { borrow(list as usize) }, state, changed: Cell::new(Changed::No), again: Cell::new(false), _ours: Ours::begin() }
    }
    /// One number for each time the list is recorded.
    pub fn id(&self) -> u64 {
        self.state.serial
    }
    /// The title's arguments on the wider root signature of its pass, and ours.
    pub fn widen(&self, wide: &ID3D12RootSignature, number: u32, buffer: u64) {
        let me = windows::core::Interface::as_raw(wide) as usize;
        if self.changed.replace(Changed::Wide(me)) == Changed::Wide(me) {
            return;
        }
        // SAFETY: the host's own with one more argument at the end, or one of ours that says itself what it takes.
        unsafe {
            self.list.SetComputeRootSignature(wide);
            match self.state.pass.and_then(|p| p.numbers.as_ref()) {
                Some(numbers) => numbers.give(&self.list, self.state),
                None => self.state.give(&self.list),
            }
            self.list.SetComputeRootUnorderedAccessView(number, buffer);
        }
    }
    /// A root signature of ours is to be set now.
    pub fn leaves(&self) {
        self.changed.set(Changed::Root);
    }
    /// The title's compute root signature, its arguments and its pipeline again, as the host last set them.
    pub fn restore(&self) {
        if self.changed.replace(Changed::No) == Changed::No {
            return;
        }
        // SAFETY: what the host itself set on this list, all of it held by the host for it.
        unsafe {
            // (One that only draws has none.)
            if self.state.root != 0 {
                self.list.SetComputeRootSignature(&*borrow::<ID3D12RootSignature>(self.state.root));
                self.state.give(&self.list);
            }
            self.list.SetPipelineState(&*borrow::<ID3D12PipelineState>(self.state.pipeline));
        }
    }
}
impl Drop for List<'_> {
    fn drop(&mut self) {
        self.restore();
    }
}
/// After a dispatch that is no pass of the title's we know: where it is one of the host's own behind one that ours went
/// behind, `go` records ours again with what the title's had. The host's is left out by the card where the title's had
/// nothing to do, and ours with it: this comes between the same two calls of the host's that say so.
/// # Safety
/// `list` is open and recorded by this thread; `now` is its own.
pub unsafe fn once_more(list: This, now: &mut State, go: impl FnOnce(&List, &'static Pass)) {
    if !std::mem::replace(&mut now.own, false) || !now.whole() {
        return;
    }
    let Some((held, pass)) = now.held.as_deref().and_then(|h| Some((h, h.pass?))) else { return };
    // SAFETY: the caller's; all of it was set on this list by the host itself, which is told of nothing and finds it as
    // it was.
    unsafe {
        let _ours = Ours::begin();
        let l = borrow::<ID3D12GraphicsCommandList>(list as usize);
        held.give_heaps(&l);
        go(&List::new(list, held), pass);
        now.give_heaps(&l);
        l.SetComputeRootSignature(&*borrow::<ID3D12RootSignature>(now.root));
        now.give(&l);
        l.SetPipelineState(&*borrow::<ID3D12PipelineState>(now.pipeline));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_are_kept_as_they_were_set() {
        let mut s = State::new();
        s.begin(true, 0);
        s.root(0x1000);
        s.constants(0, &[1, 2, 3], 4);
        s.constants(0, &[9], 5);
        s.constants(0, &[7], 63);
        s.set(2, Kind::Uav, 0xabc);
        let g = s.argument(0, Kind::Constants).unwrap() as usize;
        assert_eq!(&s.words[g].0[4..7], [1, 9, 3]);
        assert_eq!(runs(s.words[g].1).collect::<Vec<_>>(), [(4, 3), (63, 1)]);
        assert_eq!(runs(u64::MAX).collect::<Vec<_>>(), [(0, 64)]);
        assert_eq!(s.argument(2, Kind::Uav), Some(0xabc));
        assert_eq!(s.argument(2, Kind::Srv), None);
        // The same root signature again keeps them, another does not.
        s.root(0x1000);
        assert!(s.argument(2, Kind::Uav).is_some() && s.whole());
        s.root(0x2000);
        assert!(s.argument(2, Kind::Uav).is_none() && s.argument(0, Kind::Constants).is_none());
        s.constants(1, &[1; 65], 0);
        assert!(!s.whole());
    }

    #[test]
    fn a_dispatch_in_parts_is_one() {
        let made = |s: &mut State| s.part = Part::Made { waits: true };
        let further = |s: &mut State| {
            let Part::Next(n, a) = s.part else { panic!("no part comes: {:?}", s.part) };
            s.part = Part::More(n, a);
        };
        let mut s = State::new();
        s.begin(true, 0);
        assert!(!s.told(3, 0, 7), "the constant of the first part");
        made(&mut s);
        for k in 1..6 {
            assert!(!s.told(3, k * PART, 7));
            further(&mut s);
        }
        assert!(s.told(3, 0, 7), "after the last");
        assert_eq!(s.part, Part::None);
        // One part only: the constant goes back to 0 all the same.
        made(&mut s);
        assert!(s.told(3, 0, 7));
        // Not in parts so far: another constant is none of this.
        s.part = Part::Made { waits: false };
        assert!(!s.told(3, 0, 7) && !s.told(3, 12, 7));
        assert_eq!(s.part, Part::Made { waits: false });
        // Other constants while it goes on, then another pipeline.
        assert!(!s.told(3, PART, 7));
        further(&mut s);
        assert!(!s.told(3, 0, 8) && !s.told(2, 0, 7) && !s.told(2, PART, 7));
        assert_eq!(s.part, Part::More(3, 7));
        s.pipeline(0x4000);
        assert_eq!(s.part, Part::None);
    }

    #[test]
    fn what_ours_went_behind_is_held_until_the_title_goes_on() {
        let mut s = State::new();
        s.begin(false, 0x100);
        s.set_heaps([0xa0, 0xb0]);
        s.root(0x1000);
        s.constants(0, &[1, 2, 3], 4);
        s.set(2, Kind::Uav, 0xabc);
        s.hold();
        // The host's own: other views, another root signature.
        s.set_heaps([0xc0, 0]);
        s.root(0x2000);
        s.set(2, Kind::Table, 7);
        s.pipeline(0x200);
        assert!(s.own);
        let held = s.held.as_ref().unwrap();
        assert_eq!((held.heaps, held.root, held.pipeline, held.serial), ([0xa0, 0xb0], 0x1000, 0x100, s.serial));
        assert_eq!((held.argument(2, Kind::Uav), &held.words_of(0).unwrap()[4..7]), (Some(0xabc), &[1, 2, 3][..]));
        // The title's views again.
        s.set_heaps([0xa0, 0xb0]);
        assert!(s.held.is_none() && !s.own);
        // No pass of the host's came: the title goes on with its next.
        s.pipeline(0x100);
        s.hold();
        s.pipeline(0x100);
        assert!(s.held.is_some());
        s.pipeline(0x300);
        assert!(s.held.is_none());
        s.hold();
        s.begin(false, 0);
        assert!(s.held.is_none());
    }

    #[test]
    fn each_list_has_a_place_of_its_own() {
        // SAFETY: only addresses; one thread.
        unsafe {
            state(0x4000 as This).unwrap().begin(false, 0);
            state(0x4010 as This).unwrap().begin(true, 0);
            let (a, b) = (state(0x4000 as This).unwrap().serial, state(0x4010 as This).unwrap().serial);
            assert_ne!(a, b);
            assert!(state(0x4010 as This).unwrap().compute && !state(0x4000 as This).unwrap().compute);
        }
    }
}
