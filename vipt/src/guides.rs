//! What NVIDIA's denoiser is told beside the picture, set right for our light: `guides.hlsl`, run between
//! the host's own guides and the call that uses them, on textures of ours. The host's are only read.
use crate::hook::This;
use crate::list::Ours;
use crate::ngx::Map;
use crate::root::borrow;
use crate::{full_pt, host, watch};
use std::ffi::CStr;
use std::mem::ManuallyDrop;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

/// For each size of the private buffer.
const CODE: [&[u8]; 3] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/guides.dxil")),
    include_bytes!(concat!(env!("OUT_DIR"), "/guidesWide.dxil")),
    include_bytes!(concat!(env!("OUT_DIR"), "/guidesLarge.dxil")),
];
const READ: u32 = 7;
const WRITTEN: usize = 8;
const VIEWS: u32 = READ + WRITTEN as u32;
/// Tables of views in the ring: more frames than the host ever has under way.
const TURNS: u32 = 16;
const WORDS: usize = 16;

const FULL: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
/// Ours, by the register each is written at: the name the denoiser knows it by, and its format.
const OUTPUTS: [(&CStr, DXGI_FORMAT); WRITTEN] = [
    (c"DLSS.Input.DiffuseAlbedo", FULL),
    (c"DLSS.Input.SpecularAlbedo", FULL),
    (c"GBuffer.Normals", FULL),
    (c"GBuffer.Roughness", DXGI_FORMAT_R16_FLOAT),
    (c"DLSSD.SpecularHitDistance", DXGI_FORMAT_R16_FLOAT),
    (c"DLSS.Input.Bias.Current.Color.Mask", DXGI_FORMAT_R8_UNORM),
    (c"Color", FULL),
    (c"DLSSD.ResponsivityMask", DXGI_FORMAT_R16_FLOAT),
];
const ROUGH: usize = 3;
const HIT: usize = 4;
const MASK: usize = 5;
const COLOUR: usize = 6;
const QUICK: usize = 7;
/// How reflections move, by the host's own reckoning from the title's rays: with ours the denoiser finds it
/// from how far they went and the camera.
const MOVES: &CStr = c"GBuffer.SpecularMvec";

struct Pass {
    root: ID3D12RootSignature,
    state: ID3D12PipelineState,
    heap: ID3D12DescriptorHeap,
    step: u32,
}
struct Targets {
    size: [u32; 2],
    all: [ID3D12Resource; WRITTEN],
}
struct Mine {
    turn: u32,
    targets: Option<Targets>,
}
static MINE: Mutex<Mine> = Mutex::new(Mine { turn: 0, targets: None });

fn pass() -> Option<&'static Pass> {
    static PASSES: [OnceLock<Option<Pass>>; 3] = [const { OnceLock::new() }; 3];
    let level = crate::full_pt::level();
    PASSES[level].get_or_init(|| make(CODE[level]).map_err(|e| tracing::warn!(%e, "the guides' pass was refused")).ok()).as_ref()
}
/// Makes it while the game loads, before it is first needed.
pub fn prepare() {
    pass();
}
fn make(code: &[u8]) -> windows::core::Result<Pass> {
    let device = &host::host().ok_or_else(windows::core::Error::empty)?.device;
    let range = |kind, many, first| D3D12_DESCRIPTOR_RANGE { RangeType: kind, NumDescriptors: many, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: first };
    let ranges = [range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, READ, 0), range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, WRITTEN as u32, READ)];
    let all = D3D12_SHADER_VISIBILITY_ALL;
    let params = [
        D3D12_ROOT_PARAMETER { ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS, Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: WORDS as u32 } }, ShaderVisibility: all },
        D3D12_ROOT_PARAMETER { ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: ranges.as_ptr() } }, ShaderVisibility: all },
        D3D12_ROOT_PARAMETER { ParameterType: D3D12_ROOT_PARAMETER_TYPE_UAV, Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: WRITTEN as u32, RegisterSpace: 0 } }, ShaderVisibility: all },
    ];
    let _ours = Ours::begin();
    // SAFETY: descriptions whose arrays live for the calls.
    unsafe {
        let mut blob = None;
        D3D12SerializeRootSignature(&D3D12_ROOT_SIGNATURE_DESC { NumParameters: 3, pParameters: params.as_ptr(), ..Default::default() }, D3D_ROOT_SIGNATURE_VERSION_1_0, &mut blob, None)?;
        let blob = blob.ok_or_else(windows::core::Error::empty)?;
        let root: ID3D12RootSignature = device.CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()))?;
        let state = watch::compute(&root, code)?;
        let heap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: VIEWS * TURNS, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 })?;
        Ok(Pass { root, state, heap, step: device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) })
    }
}
const REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE;
fn targets(size: [u32; 2]) -> windows::core::Result<Targets> {
    let device = &host::host().ok_or_else(windows::core::Error::empty)?.device;
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut all = Vec::with_capacity(WRITTEN);
    for (_, format) in OUTPUTS {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: size[0].into(),
            Height: size[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain creation.
        unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, REST, None, &mut made)? };
        all.push(made.ok_or_else(windows::core::Error::empty)?);
    }
    tracing::info!(?size, "the guides' textures were made");
    all.try_into().map(|all| Targets { size, all }).map_err(|_| windows::core::Error::empty())
}

/// The format to read a texture in: some are made without one.
fn readable(format: DXGI_FORMAT) -> DXGI_FORMAT {
    match format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R32G32B32A32_TYPELESS => DXGI_FORMAT_R32G32B32A32_FLOAT,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_TYPELESS => DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_R16G16_TYPELESS => DXGI_FORMAT_R16G16_FLOAT,
        DXGI_FORMAT_R32_TYPELESS => DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_R16_TYPELESS => DXGI_FORMAT_R16_FLOAT,
        DXGI_FORMAT_R8_TYPELESS => DXGI_FORMAT_R8_UNORM,
        other => other,
    }
}

/// The host's values under those names, put back when this goes.
pub struct Told {
    map: Map,
    were: Vec<(&'static CStr, usize)>,
}
impl Drop for Told {
    fn drop(&mut self) {
        for (name, was) in self.were.drain(..) {
            self.map.set_resource(name, was);
        }
    }
}
/// Records our pass into the host's list and has the denoiser take what it writes. None where the light is
/// not ours, or something is missing: the denoiser is then told what the host tells it.
/// # Safety
/// `list` is open and of this thread, with everything `map` names readable by shaders in it: the host is
/// about to give both to NGX.
pub unsafe fn tell(list: This, map: &Map) -> Option<Told> {
    let world = full_pt::mirrored()?;
    let [w, h, ..] = crate::ngx::sizes()?;
    let pass = pass()?;
    let device = &host::host()?.device;
    let inputs = OUTPUTS.map(|(name, _)| map.resource(name));
    if inputs[..3].iter().any(Option::is_none) || inputs[COLOUR].is_none() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::warn!(there = ?inputs.map(|i| i.is_some()), "the denoiser is not given what our light needs"));
        return None;
    }
    let mut mine = MINE.lock().unwrap_or_else(|e| e.into_inner());
    if mine.targets.as_ref().is_none_or(|t| t.size != [w, h]) {
        let made = targets([w, h]).map_err(|e| tracing::warn!(%e, "the guides' textures were refused")).ok();
        if let Some(before) = std::mem::replace(&mut mine.targets, made) {
            host::later(Box::new(before.all));
        }
    }
    mine.turn = (mine.turn + 1) % TURNS;
    let first = mine.turn * VIEWS;
    let targets = mine.targets.as_ref()?;
    let quick = full_pt::quick();
    let drowns = full_pt::drowns();
    let (view, clip) = (map.matrix(c"WorldToViewMatrix"), map.matrix(c"ViewToClipMatrix"));
    let _ours = Ours::begin();
    // SAFETY: the caller's; our heap, textures and pipeline live as long as the lists that name them.
    unsafe {
        let start = pass.heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let place = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + ((first + i) * pass.step) as usize };
        // In the order of `guides.hlsl`: the roughness, distance, mask and picture come fourth to seventh in both.
        for (i, input) in inputs[..READ as usize].iter().enumerate() {
            let texture = input.map(|i| borrow::<ID3D12Resource>(i));
            let format = texture.as_ref().map_or(FULL, |t| readable(t.GetDesc().Format));
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            };
            device.CreateShaderResourceView(texture.as_ref().map(|t| &**t), Some(&desc), place(i as u32));
        }
        for (i, target) in targets.all.iter().enumerate() {
            device.CreateUnorderedAccessView(target, None, None, place(READ + i as u32));
        }
        let mut words = [0u32; WORDS];
        (words[0], words[1]) = (w, h);
        let bit = |i: usize, b: u32| if inputs[i].is_some() { b } else { 0 };
        words[2] = bit(HIT, 1) | bit(MASK, 2) | bit(ROUGH, 4) | u32::from(drowns) << 4 | u32::from(drowns && full_pt::looks()) << 5
            | quick.map_or(0, |q| 8 | ((q * 255.0) as u32).min(255) << 8) | ((full_pt::relief() * 255.0).round() as u32).min(255) << 24;
        if let (Some(view), Some(clip)) = (view, clip)
            && clip[0][0] > 0.0 && clip[1][1] > 0.0
        {
            words[2] |= 64;
            for axis in 0..3 {
                for j in 0..3 {
                    words[4 + axis * 4 + j] = view[j][axis].to_bits();
                }
            }
            (words[7], words[11]) = (clip[0][0].to_bits(), clip[1][1].to_bits());
        }
        let l = borrow::<ID3D12GraphicsCommandList>(list as usize);
        turn_all(&l, &targets.all, REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        l.ResourceBarrier(&[watch::everything()]);
        l.SetDescriptorHeaps(&[Some(pass.heap.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.state);
        l.SetComputeRoot32BitConstants(0, WORDS as u32, words.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.heap.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(first * pass.step) });
        l.SetComputeRootUnorderedAccessView(2, world.GetGPUVirtualAddress());
        l.Dispatch(w.div_ceil(8), h.div_ceil(8), 1);
        turn_all(&l, &targets.all, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, REST);
    }
    let mut told = Told { map: map.copy(), were: Vec::with_capacity(WRITTEN + 1) };
    for (i, (name, _)) in OUTPUTS.iter().enumerate() {
        if i == ROUGH && inputs[i].is_none() || i == COLOUR && !drowns || i == QUICK && quick.is_none() {
            continue;
        }
        told.were.push((name, inputs[i].unwrap_or(0)));
        map.set_resource(name, targets.all[i].as_raw() as usize);
    }
    if let Some(moves) = map.resource(MOVES).filter(|_| view.is_some() && clip.is_some()) {
        told.were.push((MOVES, moves));
        map.set_resource(MOVES, 0);
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| tracing::info!(there = ?inputs.map(|i| i.is_some()), camera = view.is_some() && clip.is_some(), "the denoiser is told of our light"));
    Some(told)
}
unsafe fn turn_all(l: &ID3D12GraphicsCommandList, all: &[ID3D12Resource], from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES) {
    let mut turns: Vec<D3D12_RESOURCE_BARRIER> = all
        .iter()
        .map(|t| D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER { pResource: ManuallyDrop::new(Some(t.clone())), Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, StateBefore: from, StateAfter: to }),
            },
        })
        .collect();
    // SAFETY: ours, in the state `from`; the references taken above are given back.
    unsafe {
        l.ResourceBarrier(&turns);
        for t in &mut turns {
            ManuallyDrop::drop(&mut (*t.Anonymous.Transition).pResource);
        }
    }
}
