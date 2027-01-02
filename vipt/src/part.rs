//! What VIPT does at the title's passes: the path tracer (`full_pt.rs`) is asked before and after each one it
//! takes part in, and is given from the host's own arguments what the host's crate would tell it.
use crate::host::{HostList, HostPipeline, Shader, Stage};
use crate::list::{Kind, List};
use crate::root::{self, Pass};
use crate::{full_pt, guides, ngx, rt};
use std::sync::Mutex;
use windows::Win32::Graphics::Direct3D12::*;

/// The title's other passes with rays (`RaytraceVBuffer…`): the only ones whose arguments show the instances
/// of a top level beside it.
const SHOWN: [&str; 6] = ["08e50a381bf0a55d", "0fa0a1fcb90a8d21", "381ef16494cc782d", "41d9434155880e8a", "6d7fe7745ab9c6d8", "8e5d070d8d4793ea"];
/// The title's other programs that go by the same table as `standard:CS_RaytracingResolve`: those of vehicles, people,
/// lights and waves. A build that finds views by number names for each program only what that one reads, so there what
/// paint and cloths are made of is known from these alone (`numbers::learn`).
const KIN: [&str; 77] = [
    "015832d72477fb26", "02af016b81284952", "069933f119b8dc40", "072f5fe96efd27e1", "0753e7f1ebeb1681", "0a12de46c4d5db08",
    "0ab92d33b2800cac", "0ae69044bfd15035", "12efa84143ac3f9c", "1512b6b81c4072ed", "18406421ee8b6e8f", "1c02f8131c508c75",
    "203f78efece5bbdf", "231d2daa66789312", "2582aab1c7e668e5", "2964f72e06633f7c", "2bf91065944bcff4", "2d3c50b5aff0f7fb",
    "2def80b5a6667abc", "334cf8d4ab5e2968", "38a52b258e5d26bb", "3a6594961b9247e7", "3b741eb770b99f1f", "3bc3bfd1cec35a7f",
    "3d7af3f375b862bd", "3fa1fda35402c93f", "4121071b5398393a", "470abab5c440c9c8", "4ca60aafca490f58", "4e69dc8770bf27fc",
    "523dd9fe1a846c57", "52ab310c43b9f99c", "52b84c47ea411af2", "569d5818db7555f3", "58a085bb8210cccc", "5b47ab4f89743d00",
    "61d7c3333b73892d", "67c3552004aca7aa", "7019cc71ca384dc7", "719796c2b324593d", "71d5752d4d13974c", "7bc5a66f3fe54503",
    "871583f211e7dae3", "8b789540787ce9b8", "8d7bf99583310094", "8e8696b916e3b141", "92646708c3651a59", "9453e092e33f7f9c",
    "9baa27bb65889d34", "9fb1ebea2c1a32d4", "9fd538515af9fc60", "a1266cc7391ae0d6", "a4df980a1c65fdbe", "a5dcdb5ab74beaeb",
    "a73284b60aa303ed", "a97b0de6386eca68", "b5075976aab8a28f", "b56cb5227f57e719", "c59bba942079b5d6", "ccc6eb3a3ef3e935",
    "d0130073bb6f7a7d", "d2c52fcd936985b4", "d4343b9a6e4f2717", "d46dfa0a902264ca", "d5c18b9fbcd08f36", "d6e3a104264dd4c6",
    "dd18ab2b9c21b361", "df68734027b2d0c3", "e09b484b7400df95", "e211ec7b25919742", "e5742545a3591526", "e81277c8be37103b",
    "f018c205b5199d39", "f09b1760a72a26af", "f0ded3c8f537287b", "f38d99b7a22477c9", "f639f0fc07d7a39b",
];
pub fn kin(hash: &str) -> bool {
    KIN.binary_search(&hash).is_ok()
}
/// The passes the path tracer takes part in or leaves out, and those that show it something.
pub fn wants(name: &str) -> Option<&'static str> {
    // The hash of its program, sixteen digits, wherever it stands in the name.
    let hash = name.split(|c: char| !c.is_ascii_hexdigit()).find(|w| w.len() == 16)?;
    // (The builds that find views by number are asked not to hand on raw reflections: lib.rs.)
    let more: &[&str] = if crate::numbers::here() { &KIN } else { &full_pt::RAW };
    full_pt::PASSES.iter().chain(&SHOWN).chain(more).find(|p| **p == hash).copied().or_else(|| full_pt::sun_trace(hash))
}
/// The device is there.
pub fn ready() {
    full_pt::last_time();
    crate::window::begin();
    if full_pt::enabled() {
        let _ = std::thread::Builder::new().name("vipt-passes".into()).spawn(|| {
            crate::watch::after_the_hosts();
            full_pt::prepare();
            guides::prepare();
        });
    }
}

/// The host's pipeline as the path tracer knows it: one for each pass, kept.
fn pipeline(pass: &'static Pass) -> Option<&'static HostPipeline> {
    static ALL: Mutex<Vec<(usize, Option<&'static HostPipeline>)>> = Mutex::new(Vec::new());
    let me = std::ptr::from_ref(pass) as usize;
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, p)) = all.iter().find(|(at, _)| *at == me) {
        return *p;
    }
    // One that has no room for our argument can still be left out.
    let (root, number) = match &pass.wide {
        Some((root, number)) => (Some(root.clone()), Some(*number)),
        // SAFETY: a root signature of the host's whose pipeline is alive.
        None => (Some(pass.root).filter(|&r| r != 0).map(|r| unsafe { (*root::borrow::<ID3D12RootSignature>(r)).clone() }), None),
    };
    let made = root.map(|root| {
        &*Box::leak(Box::new(HostPipeline {
            compute: true,
            root,
            stages: [Stage {
                shader: Shader { hash: pass.hash.to_owned() },
                pt_world: number,
                promoted_table_srvs: root::shown(&pass.params, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, root::TABLES),
                sizes: root::find(&pass.params, D3D12_ROOT_PARAMETER_TYPE_CBV, 128, root::SPACE).is_some(),
                numbers: pass.numbers.is_some(),
                promoted_table_uavs: root::shown(&pass.params, D3D12_DESCRIPTOR_RANGE_TYPE_UAV, root::TABLES),
                params: &pass.params,
            }],
        }))
    });
    all.push((me, made));
    made
}

pub fn before(list: &List, pass: &'static Pass) -> bool {
    if !full_pt::enabled() {
        return true;
    }
    full_pt::note_arguments(|| {
        let mut line = format!("{} {}{} thread {:?} heap {:x}", list.id(), pass.hash, if list.state.compute { " compute" } else { "" }, std::thread::current().id(), list.state.heaps[0]);
        for p in &pass.params {
            use std::fmt::Write;
            let (name, kind) = match p.kind {
                D3D12_ROOT_PARAMETER_TYPE_SRV => ('t', Kind::Srv),
                D3D12_ROOT_PARAMETER_TYPE_UAV => ('u', Kind::Uav),
                _ => continue,
            };
            if p.space == root::SPACE {
                let _ = write!(line, " {name}{}={:x}", p.register, root(list, pass, kind, p.register).unwrap_or(0));
            }
        }
        line
    });
    if pass.numbers.is_some() && !crate::numbers::readable(list.state) {
        return true;
    }
    rt::note(list, pass);
    if list.state.compute {
        beside(pass);
        crate::host::reach(&list.list, true);
    }
    let Some(p) = pipeline(pass) else { return true };
    if pass.hash == "34fb51b8a0312e82" {
        so_far();
    }
    let of = HostList::new(list);
    let size = ngx::sizes().map(|s| [s[0], s[1]]);
    // Ours that hang on a pass come first even where the title's own is left out: the one that notes where the
    // frame's objects are hangs on one of those.
    full_pt::before(&of, p, size, || rt::shifts(list, pass));
    list.restore();
    if full_pt::skips(p) {
        return false;
    }
    rt::swap(list, pass);
    true
}
/// "whole": no further part of it comes.
pub fn after(list: &List, pass: &'static Pass, whole: bool) {
    if !full_pt::enabled() {
        return;
    }
    rt::swap_back(list, pass);
    if whole {
        last(list, pass);
    }
}
/// A further part of a dispatch that the host makes in several: ours that come before it were there already.
pub fn further(list: &List, pass: &'static Pass, title: &mut dyn FnMut()) {
    if !full_pt::enabled() {
        return title();
    }
    if pipeline(pass).is_some_and(full_pt::skips) {
        return;
    }
    rt::swap(list, pass);
    title();
    rt::swap_back(list, pass);
}
/// After all of a pass.
pub fn last(list: &List, pass: &'static Pass) {
    if let Some(p) = pipeline(pass).filter(|_| full_pt::enabled()) {
        full_pt::after(&HostList::new(list), p);
    }
}
/// Ours behind a pass once more, after one of the host's own that went over them.
pub fn again(list: &List, pass: &'static Pass) {
    if let Some(p) = pipeline(pass).filter(|_| full_pt::enabled()) {
        full_pt::behind_the_hosts(&HostList::new(list), p);
    }
}
/// Said once for each pass that the host has on its compute queue, beside the drawing: what ours keep from one
/// pass to the next is only in order within one queue.
#[cold]
fn beside(pass: &'static Pass) {
    static SEEN: std::sync::Mutex<Vec<&str>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&pass.hash) {
        seen.push(pass.hash);
        tracing::info!(hash = pass.hash, many = seen.len(), "a pass on the compute queue");
    }
}
/// Now and then, for the log: what was seen, and whether the light was ours all along.
fn so_far() {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    static OURS: AtomicU64 = AtomicU64::new(0);
    let ours = OURS.fetch_add(u64::from(full_pt::mirrored().is_some()), Relaxed);
    let frames = FRAMES.fetch_add(1, Relaxed);
    if frames % 600 == 599 {
        let count = |of: &std::sync::atomic::AtomicU32| of.swap(0, Relaxed) / 600;
        tracing::info!(frames, ours, pictures = ngx::PICTURES.load(Relaxed), moved = rt::MOVED.load(Relaxed), lists = count(&crate::watch::OPENED), dispatches = count(&crate::watch::DISPATCHES), lamps = ?crate::drawn::MANY.each_ref().map(count), "so far");
    }
}
/// An argument the host set for this pass: a root descriptor at that register.
pub fn root(list: &List, pass: &Pass, kind: Kind, register: u32) -> Option<u64> {
    let of = match kind {
        Kind::Srv => D3D12_ROOT_PARAMETER_TYPE_SRV,
        Kind::Uav => D3D12_ROOT_PARAMETER_TYPE_UAV,
        _ => D3D12_ROOT_PARAMETER_TYPE_CBV,
    };
    list.state.argument(root::find(&pass.params, of, register, root::SPACE)?, kind).filter(|&v| v != 0)
}
/// Another top level for the host's next dispatch.
pub fn give_top(list: &List, pass: &Pass, register: u32, top: u64) {
    if let Some(number) = root::find(&pass.params, D3D12_ROOT_PARAMETER_TYPE_SRV, register, root::SPACE) {
        // SAFETY: that argument of the root signature that is set, and a structure the host keeps.
        unsafe { list.list.SetComputeRootShaderResourceView(number, top) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pass_is_known_by_the_hash_in_its_name() {
        for name in ["[34fb51b8a0312e82 compute]", "[34fb51b8a0312e82.compute]", "[Shader(\"34fb51b8a0312e82\", Compute)]"] {
            assert_eq!(super::wants(name), Some("34fb51b8a0312e82"));
        }
        assert_eq!(super::wants("[0123456789abcdef compute]"), None);
        assert_eq!(super::wants("a buffer 34fb51b8"), None);
    }
    /// They are looked up by halves; and a pass that ours stand on is not one we only learn from.
    #[test]
    fn those_of_one_table_are_in_order_and_apart() {
        assert!(super::KIN.is_sorted() && super::KIN.iter().all(|h| h.len() == 16));
        assert!(!super::full_pt::PASSES.iter().chain(&super::SHOWN).chain(&super::full_pt::RAW).any(|p| super::kin(p)));
        assert!(!super::full_pt::RAW.iter().any(|p| super::full_pt::PASSES.contains(p)));
        // (Asked for only in a build that finds views by number.)
        assert_eq!(super::wants("[015832d72477fb26 compute]"), None);
    }
}
