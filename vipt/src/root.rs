//! Which of the host's compute pipelines are passes of the title's that we take part in, and a root
//! signature for ours on each.
//!
//! The title's passes are known by the hash of their programs, which the host gives its pipelines as a name
//! when `LARP_NAME_OBJECTS` is set (`object.rs` and `host.rs` of VODKA; every build has it).
//!
//! Ours read what the title's pass reads, and one thing more: the path tracer's own buffer. So they are made
//! on a root signature of our own: the host's, with one more argument at its end. The host's stays as it is,
//! and so does everything the host makes with it and keeps on the disk.
use crate::hook::This;
use crate::names::Names;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

/// `u247 space1`: the path tracer's own buffer.
pub const REGISTER: u32 = 247;
/// Where the host keeps what is its own in a root signature (`ROOT_CBV_SPACE`), and the title's tables.
pub const SPACE: u32 = 1;
pub const TABLES: u32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub kind: D3D12_ROOT_PARAMETER_TYPE,
    /// Of a root descriptor or of constants; of a table, its first range.
    pub register: u32,
    pub space: u32,
    /// What it takes of the 64 words.
    pub words: u32,
    /// The ranges of a table: kind, first register, how many, space.
    pub ranges: Vec<(D3D12_DESCRIPTOR_RANGE_TYPE, u32, u32, u32)>,
}
/// The number of the argument at that register.
pub fn find(params: &[Param], kind: D3D12_ROOT_PARAMETER_TYPE, register: u32, space: u32) -> Option<u32> {
    params.iter().position(|p| p.kind == kind && p.register == register && p.space == space).map(|i| i as u32)
}
/// The registers of a kind of view that the tables show in that space.
pub fn shown(params: &[Param], kind: D3D12_DESCRIPTOR_RANGE_TYPE, space: u32) -> Vec<u32> {
    params.iter().flat_map(|p| &p.ranges).filter(|r| r.0 == kind && r.3 == space && r.2 < 64).flat_map(|r| r.1..r.1 + r.2).collect()
}
/// What a program of ours reads that no argument there shows, by the list in its own container (`PSV0`: a kind of view,
/// a space, the first register and the last). A pipeline of the two is refused with "invalid parameter", no more said.
/// (Samplers are not looked at: they are in the root signature itself.)
pub fn lacking(params: &[Param], code: &[u8]) -> Vec<String> {
    let word = |at: usize| code.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let reads = || -> Option<Vec<[u32; 3]>> {
        let mut parts = (0..word(28)? as usize).filter_map(|i| word(32 + 4 * i)).map(|at| at as usize);
        let part = parts.find(|&at| code.get(at..at + 4).is_some_and(|name| name == b"PSV0"))? + 8;
        let many = part + 4 + word(part)? as usize;
        let size = word(many + 4)? as usize;
        (0..word(many)? as usize).map(|i| many + 8 + i * size).map(|at| Some([word(at)?, word(at + 4)?, word(at + 8)?])).collect()
    };
    let shows = |class: char, space: u32, register: u32| {
        let (root, table) = match class {
            'b' => (D3D12_ROOT_PARAMETER_TYPE_CBV, D3D12_DESCRIPTOR_RANGE_TYPE_CBV),
            't' => (D3D12_ROOT_PARAMETER_TYPE_SRV, D3D12_DESCRIPTOR_RANGE_TYPE_SRV),
            _ => (D3D12_ROOT_PARAMETER_TYPE_UAV, D3D12_DESCRIPTOR_RANGE_TYPE_UAV),
        };
        (class == 'u' && (register, space) == (REGISTER, SPACE))
            || find(params, root, register, space).is_some()
            || (class == 'b' && find(params, D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS, register, space).is_some())
            || params.iter().flat_map(|p| &p.ranges).any(|r| r.0 == table && r.3 == space && (r.1..r.1.saturating_add(r.2)).contains(&register))
    };
    let named = |[kind, space, register]: [u32; 3]| {
        let class = match kind {
            2 => 'b',
            3..=5 => 't',
            6..=9 => 'u',
            _ => return None,
        };
        (!shows(class, space, register)).then(|| format!("{class}{register} space{space}"))
    };
    reads().unwrap_or_default().into_iter().filter_map(named).collect()
}

/// What the arguments of a root signature are.
/// # Safety
/// Every array they point at is as long as they say.
unsafe fn described(params: &[D3D12_ROOT_PARAMETER1]) -> Vec<Param> {
    // SAFETY: the caller's.
    unsafe {
        params
            .iter()
            .map(|p| match p.ParameterType {
                D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS => {
                    let c = p.Anonymous.Constants;
                    Param { kind: p.ParameterType, register: c.ShaderRegister, space: c.RegisterSpace, words: c.Num32BitValues, ranges: Vec::new() }
                }
                D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE => {
                    let t = p.Anonymous.DescriptorTable;
                    let ranges: Vec<_> = if t.NumDescriptorRanges == 0 { &[][..] } else { std::slice::from_raw_parts(t.pDescriptorRanges, t.NumDescriptorRanges as usize) }
                        .iter()
                        .map(|r| (r.RangeType, r.BaseShaderRegister, r.NumDescriptors, r.RegisterSpace))
                        .collect();
                    let first = ranges.first().copied().unwrap_or_default();
                    Param { kind: p.ParameterType, register: first.1, space: first.3, words: 1, ranges }
                }
                _ => {
                    let d = p.Anonymous.Descriptor;
                    Param { kind: p.ParameterType, register: d.ShaderRegister, space: d.RegisterSpace, words: 2, ranges: Vec::new() }
                }
            })
            .collect()
    }
}
/// The arguments of a root signature, by the bytes it is made of.
pub fn read(bytes: &[u8]) -> Option<Vec<Param>> {
    // SAFETY: the reader keeps what it read alive as long as it lives, which is to the end.
    unsafe {
        let mut reader: Option<ID3D12VersionedRootSignatureDeserializer> = None;
        D3D12CreateVersionedRootSignatureDeserializer(bytes.as_ptr().cast(), bytes.len(), &ID3D12VersionedRootSignatureDeserializer::IID, std::ptr::from_mut(&mut reader).cast()).ok()?;
        let reader = reader?;
        let one = &(*reader.GetRootSignatureDescAtVersion(D3D_ROOT_SIGNATURE_VERSION_1_1).ok()?).Anonymous.Desc_1_1;
        Some(if one.NumParameters == 0 { Vec::new() } else { described(std::slice::from_raw_parts(one.pParameters, one.NumParameters as usize)) })
    }
}

/// The host's root signature as it was written, and with our argument.
/// (What it is made of, the bytes of the wider one, the number of our argument.)
///
/// `names` says what name of ours each register of the host's gets; the numbers of the arguments stay the
/// host's, and so does everything it sets.
pub fn wider(bytes: &[u8], names: Option<&Names>) -> Result<(Vec<Param>, Vec<u8>, u32), String> {
    let said = |what: &str, e: windows::core::Error| format!("{what}: {e}");
    // SAFETY: the reader keeps what it read alive as long as it lives, which is to the end; every array it
    // points at is as long as it says.
    unsafe {
        let mut reader: Option<ID3D12VersionedRootSignatureDeserializer> = None;
        D3D12CreateVersionedRootSignatureDeserializer(bytes.as_ptr().cast(), bytes.len(), &ID3D12VersionedRootSignatureDeserializer::IID, std::ptr::from_mut(&mut reader).cast())
            .map_err(|e| said("unreadable", e))?;
        let reader = reader.ok_or("unreadable")?;
        let desc = &*reader.GetRootSignatureDescAtVersion(D3D_ROOT_SIGNATURE_VERSION_1_1).map_err(|e| said("of another version", e))?;
        let one = &desc.Anonymous.Desc_1_1;
        let slice = |p: *const D3D12_ROOT_PARAMETER1, n: u32| if n == 0 { &[][..] } else { std::slice::from_raw_parts(p, n as usize) };
        let mut params = slice(one.pParameters, one.NumParameters).to_vec();
        let known = described(&params);
        if find(&known, D3D12_ROOT_PARAMETER_TYPE_UAV, REGISTER, SPACE).is_some() {
            return Err("has our argument already: is this a build with the path tracing inside?".into());
        }
        let words = known.iter().map(|p| p.words).sum::<u32>();
        if words > 62 {
            return Err(format!("has no room for our argument ({words} words of 64)"));
        }
        let mut known = known;
        let mut split: Vec<Vec<D3D12_DESCRIPTOR_RANGE1>> = Vec::new();
        if let Some(names) = names {
            for (p, k) in params.iter_mut().zip(&mut known) {
                match p.ParameterType {
                    D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS => {}
                    D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE => {
                        // Each view of a table gets its own name, in the place it has.
                        let t = p.Anonymous.DescriptorTable;
                        let (mut one, mut next) = (Vec::new(), 0);
                        for r in if t.NumDescriptorRanges == 0 { &[][..] } else { std::slice::from_raw_parts(t.pDescriptorRanges, t.NumDescriptorRanges as usize) } {
                            let at = if r.OffsetInDescriptorsFromTableStart == D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND { next } else { r.OffsetInDescriptorsFromTableStart };
                            if r.NumDescriptors > 256 || r.RegisterSpace != TABLES {
                                one.push(D3D12_DESCRIPTOR_RANGE1 { OffsetInDescriptorsFromTableStart: at, ..*r });
                            } else {
                                for i in 0..r.NumDescriptors {
                                    let (register, space) = names.of(p.ParameterType, r.RangeType, r.BaseShaderRegister + i, r.RegisterSpace);
                                    one.push(D3D12_DESCRIPTOR_RANGE1 { NumDescriptors: 1, BaseShaderRegister: register, RegisterSpace: space, OffsetInDescriptorsFromTableStart: at + i, ..*r });
                                }
                            }
                            next = at.saturating_add(r.NumDescriptors);
                        }
                        k.ranges = one.iter().map(|r| (r.RangeType, r.BaseShaderRegister, r.NumDescriptors, r.RegisterSpace)).collect();
                        (k.register, k.space) = k.ranges.first().map_or((0, 0), |r| (r.1, r.3));
                        split.push(one);
                        let one = split.last().map_or(&[][..], |v| v);
                        p.Anonymous.DescriptorTable = D3D12_ROOT_DESCRIPTOR_TABLE1 { NumDescriptorRanges: one.len() as u32, pDescriptorRanges: one.as_ptr() };
                    }
                    kind => {
                        let d = p.Anonymous.Descriptor;
                        let (register, space) = names.of(kind, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, d.ShaderRegister, d.RegisterSpace);
                        p.Anonymous.Descriptor = D3D12_ROOT_DESCRIPTOR1 { ShaderRegister: register, RegisterSpace: space, Flags: d.Flags };
                        (k.register, k.space) = (register, space);
                    }
                }
            }
        }
        let number = params.len() as u32;
        params.push(D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_UAV,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                Descriptor: D3D12_ROOT_DESCRIPTOR1 { ShaderRegister: REGISTER, RegisterSpace: SPACE, Flags: D3D12_ROOT_DESCRIPTOR_FLAG_DATA_VOLATILE },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        });
        let mut with = std::ptr::read(one);
        with.NumParameters = params.len() as u32;
        with.pParameters = params.as_ptr();
        let with = D3D12_VERSIONED_ROOT_SIGNATURE_DESC { Version: D3D_ROOT_SIGNATURE_VERSION_1_1, Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 { Desc_1_1: with } };
        let (mut blob, mut error) = (None, None);
        D3D12SerializeVersionedRootSignature(&with, &mut blob, Some(&mut error)).map_err(|e| said("not to be widened", e))?;
        let blob = blob.ok_or("not to be widened")?;
        let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()).to_vec();
        Ok((known, bytes, number))
    }
}

/// The bytes each root signature was made of, by address: what is made there later takes its place.
static WRITTEN: Mutex<Option<HashMap<usize, Arc<[u8]>>>> = Mutex::new(None);
pub fn written(root: usize, bytes: &[u8]) {
    crate::numbers::root_made(root, bytes);
    crate::drawn::root_made(root);
    WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(root, bytes.into());
}

pub fn bytes(root: usize) -> Option<Arc<[u8]>> {
    WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&root).cloned()
}
/// What `look` finds in the arguments of a root signature.
pub fn with<T>(bytes: &[u8], look: impl FnOnce(&[D3D12_ROOT_PARAMETER1]) -> T) -> Option<T> {
    // SAFETY: the reader keeps what it read alive as long as it lives, which is to the end.
    unsafe {
        let mut reader: Option<ID3D12VersionedRootSignatureDeserializer> = None;
        D3D12CreateVersionedRootSignatureDeserializer(bytes.as_ptr().cast(), bytes.len(), &ID3D12VersionedRootSignatureDeserializer::IID, std::ptr::from_mut(&mut reader).cast()).ok()?;
        let reader = reader?;
        let one = &(*reader.GetRootSignatureDescAtVersion(D3D_ROOT_SIGNATURE_VERSION_1_1).ok()?).Anonymous.Desc_1_1;
        Some(look(if one.NumParameters == 0 { &[] } else { std::slice::from_raw_parts(one.pParameters, one.NumParameters as usize) }))
    }
}

/// A pass of the title's that we take part in, or leave out.
pub struct Pass {
    /// The hash of its program.
    pub hash: &'static str,
    /// The host's root signature for it, and what that is made of.
    pub root: usize,
    pub params: Vec<Param>,
    /// The same with our argument, and the number of that; none where it cannot be.
    pub wide: Option<(ID3D12RootSignature, u32)>,
    /// Where the build finds the title's views by number.
    pub numbers: Option<crate::numbers::Numbered>,
    /// One we only learn from, there (`part::kin`).
    pub kin: Option<Arc<crate::numbers::Map>>,
    /// The host dispatches it in several parts (`list::Part`).
    pub parts: AtomicBool,
    /// Not a dispatch: it draws lamps (`drawn.rs`).
    pub draws: bool,
}

/// The pipelines that are such passes, by address: asked at each pipeline the host sets.
const PLACES: usize = 4096;
static PIPELINES: [(AtomicUsize, AtomicPtr<Pass>); PLACES] = [const { (AtomicUsize::new(0), AtomicPtr::new(std::ptr::null_mut())) }; PLACES];
/// The root signature each compute pipeline was made with.
static MADE_WITH: Mutex<Option<HashMap<usize, usize>>> = Mutex::new(None);
/// In a place whose pipeline is gone: the search goes on past it.
const GONE: usize = 1;
/// In one that is being filled.
const BUSY: usize = 2;

fn first(pipeline: usize) -> usize {
    (pipeline >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52
}
#[inline]
pub fn pass(pipeline: usize) -> Option<&'static Pass> {
    let at = first(pipeline);
    for i in 0..PLACES {
        let (who, what) = &PIPELINES[(at + i) % PLACES];
        match who.load(Acquire) {
            0 => return None,
            // SAFETY: written whole before the address beside it, and never freed.
            w if w == pipeline => return unsafe { what.load(Acquire).as_ref() },
            _ => {}
        }
    }
    None
}
/// A compute pipeline was made at this address: what was there before is gone.
pub fn pipeline_made(pipeline: usize, root: usize) {
    MADE_WITH.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(pipeline, root);
    gone(pipeline);
}
/// The host's pipeline at this address draws lamps with that program.
pub fn draws(pipeline: usize, hash: &'static str) {
    static ALL: Mutex<Vec<&'static Pass>> = Mutex::new(Vec::new());
    let pass = {
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        match all.iter().find(|p| p.hash == hash) {
            Some(p) => *p,
            None => {
                tracing::info!(hash, "a program of the title's that draws lamps");
                all.push(Box::leak(Box::new(Pass { hash, root: 0, params: Vec::new(), wide: None, numbers: None, kin: None, parts: AtomicBool::new(false), draws: true })));
                all[all.len() - 1]
            }
        }
    };
    if let Err(why) = place(pipeline, pass) {
        tracing::warn!(hash, "a pipeline that draws lamps {why}");
    }
}
/// What was at this address before is no more.
pub fn gone(pipeline: usize) {
    let at = first(pipeline);
    for i in 0..PLACES {
        let (who, _) = &PIPELINES[(at + i) % PLACES];
        match who.load(Acquire) {
            0 => return,
            w if w == pipeline => return who.store(GONE, Release),
            _ => {}
        }
    }
}
/// With a folder `passes` beside the settings, the host's program and root signature of each pass are written
/// there: how a build numbers what its passes read is learned from them (`tools/registers.py`).
pub fn dumps() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::folder().is_some_and(|d| d.join("passes").is_dir()))
}
fn dump(hash: &str, root: &[u8], code: &[u8]) {
    let Some(at) = crate::folder().map(|d| d.join("passes")) else { return };
    let _ = std::fs::write(at.join(format!("{hash}.root")), root);
    let _ = std::fs::write(at.join(format!("{hash}.dxil")), code);
}
/// The program of each pipeline that was made and has no name yet.
static PROGRAMS: Mutex<Option<HashMap<usize, Vec<u8>>>> = Mutex::new(None);
pub fn program(pipeline: usize, code: &[u8]) {
    PROGRAMS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(pipeline, code.to_vec());
}
/// The same as a number, for the log.
pub fn program_at(pipeline: usize) -> Option<u64> {
    PROGRAMS.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&pipeline).map(|c| crate::names::program(c))
}
/// Whether the host has given that pipeline no name: those of the title's passes have one, its own have none.
pub fn nameless(pipeline: usize) -> bool {
    PROGRAMS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|p| p.contains_key(&pipeline))
}
/// It has a name now: its program is kept no longer.
pub fn program_of(pipeline: usize) -> Option<Vec<u8>> {
    PROGRAMS.lock().unwrap_or_else(|e| e.into_inner()).as_mut()?.remove(&pipeline)
}

/// The host named a pipeline: it is the title's pass `hash`.
pub fn pipeline_named(pipeline: usize, hash: &'static str, code: Vec<u8>) -> Result<&'static Pass, String> {
    let program = crate::names::program(&code);
    let (pass, layout) = taken(pipeline, hash, program, Some(&code))?;
    place(pipeline, pass)?;
    if let Some(layout) = layout {
        crate::maps::ask(crate::maps::Asked { pipeline, pass, layout, program, code });
    }
    Ok(pass)
}
/// Its registers are known now: the pass takes the place of the one it was taken down as.
pub fn again(pipeline: usize, was: &'static Pass, program: u64) -> Result<(), String> {
    let (pass, _) = taken(pipeline, was.hash, program, None)?;
    let at = first(pipeline);
    for i in 0..PLACES {
        let (who, what) = &PIPELINES[(at + i) % PLACES];
        match who.load(Acquire) {
            0 => break,
            // (Not if another pipeline was made at this address meanwhile.)
            w if w == pipeline => {
                let _ = what.compare_exchange(std::ptr::from_ref(was).cast_mut(), std::ptr::from_ref(pass).cast_mut(), AcqRel, Acquire);
                break;
            }
            _ => {}
        }
    }
    Ok(())
}
/// The pass on that pipeline, and its layout if what its registers hold is still to be learned.
fn taken(pipeline: usize, hash: &'static str, program: u64, code: Option<&[u8]>) -> Result<(&'static Pass, Option<u64>), String> {
    let root = MADE_WITH.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&pipeline).copied()).ok_or("was not seen being made")?;
    let bytes = WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&root).cloned()).ok_or("has a root signature that was not seen being made")?;
    if let Some(code) = code.filter(|_| dumps()) {
        dump(hash, &bytes, code);
    }
    if let Some(code) = code.filter(|_| crate::numbers::here()) {
        return numbered(hash, root, &bytes, code).map(|p| (p, None));
    }
    let Some(names) = crate::names::of(hash, program) else {
        let (params, ..) = wider(&bytes, None).inspect_err(|_| crate::maps::lacks(hash))?;
        let layout = crate::names::layout(&params);
        return Ok((Box::leak(Box::new(Pass { hash, root, params, wide: None, numbers: None, kin: None, parts: AtomicBool::new(false), draws: false })), Some(layout)));
    };
    // The table does not say how these are laid out, and the host makes a second form of some.
    if crate::full_pt::RAW.contains(&hash) && let Ok((params, ..)) = wider(&bytes, None) {
        crate::names::laid(hash, program, crate::names::layout(&params));
    }
    // The same for every pipeline on root signatures of the same bytes: ours are made once for each
    // pass, since two passes may name the same argument differently.
    type Wide = Result<(Vec<Param>, ID3D12RootSignature, u32), String>;
    static WIDE: Mutex<Option<HashMap<(&'static str, u64, Arc<[u8]>), Wide>>> = Mutex::new(None);
    let wide = WIDE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_default()
        .entry((hash, program, bytes.clone()))
        .or_insert_with(|| {
            let (params, with, number) = wider(&bytes, names.as_ref())?;
            let host = crate::host::host().ok_or("came before the device")?;
            // SAFETY: bytes the runtime itself wrote.
            let made: ID3D12RootSignature = unsafe { host.device.CreateRootSignature(0, &with) }.map_err(|e| format!("cannot have a wider root signature: {e}"))?;
            Ok((params, made, number))
        })
        .clone();
    let (params, wide) = match wide {
        Ok((params, made, number)) => (params, Some((made, number))),
        Err(why) => {
            tracing::warn!(hash, "a pass of the title's {why}");
            (Vec::new(), None)
        }
    };
    Ok((Box::leak(Box::new(Pass { hash, root, params, wide, numbers: None, kin: None, parts: AtomicBool::new(false), draws: false })), None))
}
/// The same in a build that finds the title's views by number.
fn numbered(hash: &'static str, root: usize, bytes: &[u8], code: &[u8]) -> Result<&'static Pass, String> {
    let leave = |params| Ok(&*Box::leak(Box::new(Pass { hash, root, params, wide: None, numbers: None, kin: None, parts: AtomicBool::new(false), draws: false })));
    let (theirs, ..) = wider(bytes, None)?;
    if crate::part::kin(hash) {
        let map = crate::numbers::is(&theirs).then(|| crate::numbers::kin(hash, code)).flatten().ok_or("is not in the build's store of shaders")?;
        return Ok(Box::leak(Box::new(Pass { hash, root, params: theirs, wide: None, numbers: None, kin: Some(map), parts: AtomicBool::new(false), draws: false })));
    }
    // A pass that none of ours stands on is only left out.
    let Some(want) = crate::names::wanted(hash) else { return leave(theirs) };
    if !crate::numbers::is(&theirs) {
        return leave(theirs);
    }
    let made = crate::numbers::pass(hash, code, &want).and_then(|(numbers, params, with, number)| {
        let host = crate::host::host().ok_or("came before the device")?;
        // SAFETY: bytes the runtime itself wrote.
        let made: ID3D12RootSignature = unsafe { host.device.CreateRootSignature(0, &with) }.map_err(|e| format!("cannot have a root signature of ours: {e}"))?;
        Ok(Pass { hash, root, params, wide: Some((made, number)), numbers: Some(numbers), kin: None, parts: AtomicBool::new(false), draws: false })
    });
    match made {
        Ok(pass) => Ok(Box::leak(Box::new(pass))),
        Err(why) => {
            crate::maps::lacks(hash);
            tracing::warn!(hash, "a pass of the title's {why}");
            leave(theirs)
        }
    }
}
/// From now on a list that sets this pipeline is at that pass.
fn place(pipeline: usize, made: &'static Pass) -> Result<(), String> {
    let at = first(pipeline);
    for i in 0..PLACES {
        let (who, what) = &PIPELINES[(at + i) % PLACES];
        let w = who.load(Acquire);
        // (Pipelines are named on several threads, each its own: a place is taken once.)
        if (w == pipeline || w == 0 || w == GONE) && who.compare_exchange(w, BUSY, AcqRel, Acquire).is_ok() {
            what.store(std::ptr::from_ref(made).cast_mut(), Release);
            who.store(pipeline, Release);
            return Ok(());
        }
    }
    Err("is one too many".into())
}

/// The object at that address, without taking part in its life.
/// # Safety
/// It is one of that kind, and alive.
pub unsafe fn borrow<T: Interface>(object: usize) -> ManuallyDrop<T> {
    // SAFETY: the caller's.
    ManuallyDrop::new(unsafe { T::from_raw(object as This) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A root signature like the host's: constants, a table, a buffer.
    fn like_the_hosts(words: u32) -> Vec<u8> {
        let range = D3D12_DESCRIPTOR_RANGE1 { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV, NumDescriptors: 3, BaseShaderRegister: 40, RegisterSpace: TABLES, ..Default::default() };
        let params = [
            D3D12_ROOT_PARAMETER1 { ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS, Anonymous: D3D12_ROOT_PARAMETER1_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: words } }, ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL },
            D3D12_ROOT_PARAMETER1 { ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, Anonymous: D3D12_ROOT_PARAMETER1_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE1 { NumDescriptorRanges: 1, pDescriptorRanges: &range } }, ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL },
            D3D12_ROOT_PARAMETER1 { ParameterType: D3D12_ROOT_PARAMETER_TYPE_SRV, Anonymous: D3D12_ROOT_PARAMETER1_0 { Descriptor: D3D12_ROOT_DESCRIPTOR1 { ShaderRegister: 248, RegisterSpace: SPACE, ..Default::default() } }, ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL },
        ];
        let one = D3D12_ROOT_SIGNATURE_DESC1 { NumParameters: 3, pParameters: params.as_ptr(), Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED, ..Default::default() };
        let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC { Version: D3D_ROOT_SIGNATURE_VERSION_1_1, Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 { Desc_1_1: one } };
        let mut blob = None;
        // SAFETY: everything it points at is alive.
        unsafe {
            D3D12SerializeVersionedRootSignature(&desc, &mut blob, None).unwrap();
            let blob = blob.unwrap();
            std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()).to_vec()
        }
    }

    #[test]
    fn what_a_pass_does_not_hand_over_is_named() {
        let code = include_bytes!("full_pt/lampsMask.dxil");
        // The constants and none of the title's tables, as with `LARP_PROMOTE_BINDINGS=0`.
        let (mut params, ..) = wider(&like_the_hosts(8), None).unwrap();
        assert_eq!(lacking(&params, code), ["t2 space2", "t10 space2"]);
        params[1].ranges = vec![(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 0, 19, TABLES)];
        assert!(lacking(&params, code).is_empty());
        // Nothing that could be read is no fault of the pass's.
        assert!(lacking(&params, b"DXBC").is_empty());
    }
    #[test]
    fn ours_comes_last_and_the_rest_keeps_its_numbers() {
        let (params, with, number) = wider(&like_the_hosts(8), None).unwrap();
        assert_eq!((params.len(), number), (3, 3));
        assert_eq!(find(&params, D3D12_ROOT_PARAMETER_TYPE_SRV, 248, SPACE), Some(2));
        assert_eq!(shown(&params, D3D12_DESCRIPTOR_RANGE_TYPE_SRV, TABLES), [40, 41, 42]);
        // Read again it is refused: ours is in it.
        assert!(wider(&with, None).unwrap_err().contains("already"));
    }

    #[test]
    fn a_full_one_is_left_alone() {
        assert!(wider(&like_the_hosts(59), None).is_ok());
        assert!(wider(&like_the_hosts(60), None).unwrap_err().contains("no room"));
    }
}
