//! The host's ray scene, as its own passes are given it: top levels, their instances, the triangles' pool and
//! the shifts of the title's tables. All of it is in the arguments of the title's ray tracing passes.
use crate::host::HostList;
use crate::list::{Kind, List};
use crate::root::Pass;
use crate::{full_pt, part};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::*};

/// The host's registers (`larp_shader::emit::sites`): top levels, then the shifts; the pool.
const TOPS: u32 = 248;
const SHIFTS: u32 = 253;
const POOL: u32 = 254;

/// The pool of triangles, one for the whole run.
static TRIANGLES: AtomicU64 = AtomicU64::new(0);
/// Top level → its instances, as the passes that read both show them.
static INSTANCES: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
/// How often a top level had other instances than before.
pub static MOVED: AtomicU64 = AtomicU64::new(0);
/// Heap of views → the shifts of the tables in it.
static SHIFTED: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());

/// The entries of the title's second table that name the scenes its probes' rays go through.
const SCENES: [(u32, u32); 2] = [(1, 8), (1, 24)];
/// What this pass of the title's shows of the scene.
pub fn note(list: &List, pass: &'static Pass) {
    if let Some(numbers) = &pass.numbers {
        if pass.hash == full_pt::PROBE_TRACE {
            for (k, entry) in SCENES.into_iter().enumerate() {
                full_pt::note_scene(pass.hash, k as u32, numbers.top(list.state, entry));
            }
        }
        return;
    }
    let root = |kind, register| part::root(list, pass, kind, register);
    if let Some(shifts) = root(Kind::Srv, SHIFTS) {
        let mut all = SHIFTED.lock().unwrap_or_else(|e| e.into_inner());
        let heap = list.state.heaps[0];
        match all.iter_mut().find(|(h, _)| *h == heap) {
            Some(one) => one.1 = shifts,
            None => all.push((heap, shifts)),
        }
    }
    if let Some(pool) = root(Kind::Uav, POOL) {
        TRIANGLES.store(pool, Relaxed);
        for k in 0..2 {
            if let (Some(top), Some(instances)) = (root(Kind::Srv, TOPS + k), root(Kind::Uav, TOPS + k)) {
                let mut all = INSTANCES.lock().unwrap_or_else(|e| e.into_inner());
                match all.iter_mut().find(|(t, _)| *t == top) {
                    Some(one) if one.1 == instances => {}
                    Some(one) => {
                        MOVED.fetch_add(1, Relaxed);
                        one.1 = instances;
                    }
                    None => {
                        tracing::info!(k, top = format_args!("{top:#x}"), instances = format_args!("{instances:#x}"), known = all.len(), "a top level");
                        all.push((top, instances));
                    }
                }
            }
        }
    }
    for k in 0..2 {
        full_pt::note_scene(pass.hash, k, root(Kind::Srv, TOPS + k));
    }
}
/// The shifts for the views this list uses.
pub fn shifts(list: &List, pass: &'static Pass) -> Option<u64> {
    if pass.numbers.is_some() {
        return shift_table();
    }
    part::root(list, pass, Kind::Srv, SHIFTS).or_else(|| SHIFTED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(h, _)| *h == list.state.heaps[0]).map(|s| s.1))
}

// In a build that finds views by number the arguments say none of this. It is seen being made instead.
/// The one table of shifts.
static TABLE: AtomicU64 = AtomicU64::new(0);
pub fn shift_table() -> Option<u64> {
    Some(TABLE.load(Relaxed)).filter(|&t| t != 0)
}
/// The host named a buffer.
pub fn named(name: &str, address: impl FnOnce() -> u64) {
    if name.ends_with("the positions' pool") {
        TRIANGLES.store(address(), Relaxed);
    } else if name == "pc raw view shifts by view heap slot" {
        TABLE.store(address(), Relaxed);
    } else {
        return;
    }
    tracing::info!(name, "a buffer of the host's");
}
/// Descriptions of instances → the array with the place of each one's triangles, as the pass that writes both was
/// given them; the newest last.
static ARRAYS: Mutex<VecDeque<(u64, u64)>> = Mutex::new(VecDeque::new());
pub fn arrays(descriptions: u64, array: u64) {
    let mut all = ARRAYS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|a| a.0 != descriptions);
    if all.len() >= 256 {
        all.pop_front();
    }
    all.push_back((descriptions, array));
}
/// A top level is built at `top` from those descriptions.
pub fn built(top: u64, descriptions: u64) {
    let Some(array) = ARRAYS.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|a| a.0 == descriptions).map(|a| a.1) else { return };
    let mut all = INSTANCES.lock().unwrap_or_else(|e| e.into_inner());
    match all.iter_mut().find(|(t, _)| *t == top) {
        Some(one) if one.1 == array => {}
        Some(one) => {
            MOVED.fetch_add(1, Relaxed);
            one.1 = array;
        }
        None => {
            tracing::info!(top = format_args!("{top:#x}"), instances = format_args!("{array:#x}"), known = all.len(), "a top level is built");
            all.push((top, array));
        }
    }
}
/// Views of top levels, by their place in the heap as this program sees it.
static VIEWS: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
pub fn viewed(place: usize, top: u64) {
    VIEWS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(place, top);
}
pub fn top_at(place: usize) -> Option<u64> {
    VIEWS.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&place).copied().filter(|&t| t != 0)
}
/// The top level at that address and its instances.
pub fn structure(_: &HostList, top: Option<u64>, _: &str, _: u32) -> Option<(u64, u64)> {
    let top = top?;
    INSTANCES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(t, _)| *t == top).copied()
}
pub fn pool() -> Option<u64> {
    Some(TRIANGLES.load(Relaxed)).filter(|&p| p != 0)
}

/// The title's own rays to its lamps look for shadows in the structure with every near object, not in its
/// reduced one: from before that dispatch until after it.
pub fn swap(list: &List, pass: &'static Pass) {
    if pass.hash == full_pt::LAMP_SHADOWS
        && let Some(own) = part::root(list, pass, Kind::Srv, TOPS)
        && let Some(near) = full_pt::swap_scene(pass.hash, Some(own)).filter(|&n| n != own)
    {
        part::give_top(list, pass, TOPS, near);
    }
}
pub fn swap_back(list: &List, pass: &'static Pass) {
    if pass.hash == full_pt::LAMP_SHADOWS
        && let Some(own) = part::root(list, pass, Kind::Srv, TOPS)
    {
        part::give_top(list, pass, TOPS, own);
    }
}
