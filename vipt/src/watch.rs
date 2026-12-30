//! The host's device, its pipelines and its command lists, watched from the moment it makes them.
//!
//! `crate::part` is told of each dispatch of a pass it wants, before and after, and may record passes of its
//! own there or leave the title's out. Everything else goes through as it came.
use crate::hook::{This, Watched};
use crate::list::{self, Kind, List, METHODS, Ours, Part};
use crate::{drawn, host, part, root};
use std::ffi::c_void;
use std::mem::{ManuallyDrop, offset_of};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, w};

static DEVICES: Watched<4> = Watched::new();
static BUFFERS: Watched<2> = Watched::new();
static PIPELINES: Watched<1> = Watched::new();
static CLOSED: Watched<1> = Watched::new();
static LISTS: list::Methods = list::Methods;
/// Pipelines the host named, and those that are passes we want: for the log.
pub static NAMED: AtomicU32 = AtomicU32::new(0);
pub static FOUND: AtomicU32 = AtomicU32::new(0);
/// Lists opened, and dispatches that came by.
pub static OPENED: AtomicU32 = AtomicU32::new(0);
pub static DISPATCHES: AtomicU32 = AtomicU32::new(0);

/// The module that imports Direct3D for the host: its program, or the library that holds its engine.
pub fn module() -> Option<HMODULE> {
    // SAFETY: plain queries of what is loaded.
    unsafe {
        let engines = [w!("larp_runtime.dll"), w!("tequila_native.dll")];
        engines.into_iter().find_map(|name| GetModuleHandleW(name).ok()).or_else(|| GetModuleHandleW(None).ok())
    }
}

/// Whether the build runs its native renderer. It draws the game with programs of its own: the passes ours stand
/// among are not there. (The libraries that hold it in Tequila and in Vodka Continued.)
pub fn native() -> bool {
    static NATIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NATIVE.get_or_init(|| {
        // SAFETY: plain queries of what is loaded.
        let loaded = |name: PCWSTR| unsafe { GetModuleHandleW(name) }.is_ok();
        loaded(w!("tequila_native.dll")) || loaded(w!("hustler_game.dll"))
    })
}

/// Begins to watch. To be called before the host makes its device; false where it cannot be.
pub fn begin() -> bool {
    let Some(module) = module() else { return false };
    // SAFETY: the host's own module, whose imports the loader resolved; ours takes the same arguments.
    unsafe { crate::hook::import(module, "d3d12.dll", "D3D12CreateDevice", create_device as *const () as usize, &CREATE) }
}

type CreateDevice = unsafe extern "system" fn(This, i32, *const GUID, *mut This) -> HRESULT;
static CREATE: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn create_device(adapter: This, level: i32, id: *const GUID, out: *mut This) -> HRESULT {
    // SAFETY: the host's own arguments.
    unsafe {
        let old: CreateDevice = std::mem::transmute(CREATE.load(Relaxed));
        let r = old(adapter, level, id, out);
        if r.is_ok() && !out.is_null() && !(*out).is_null() {
            let object = ManuallyDrop::new(IUnknown::from_raw(*out));
            if let Ok(device) = object.cast::<ID3D12Device>() {
                device_made(&device);
            }
        }
        r
    }
}


/// What the host itself made so far, on any device.
static HOST_PIPELINES: AtomicU32 = AtomicU32::new(0);
static HOST_ROOTS: AtomicU32 = AtomicU32::new(0);
/// Returns once the host has made a pipeline of its own, or after a minute without one.
///
/// NVIDIA's driver numbers the static samplers of all root signatures in the order they are first made, and a
/// pipeline that comes from the host's store on the disk holds the numbers of the run that compiled it. So the
/// hosts make theirs first, always in the same order, in the few milliseconds after the device (their
/// `pipeline/samplers.rs`). One of ours among them moves those that follow: the title then reads its table of
/// colours without blending (a picture like an oil painting), skin turns dark and shadows get steps, for the whole run,
/// with no error. Nothing with a sampler is made before this returns.
pub fn after_the_hosts() {
    let start = std::time::Instant::now();
    while HOST_PIPELINES.load(Relaxed) == 0 && start.elapsed().as_secs() < 60 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    tracing::info!(ms = start.elapsed().as_millis() as u64, root_signatures = HOST_ROOTS.load(Relaxed), "the host's samplers were made before ours");
}

/// A device was made: what the host makes with it from now on is watched.
fn device_made(device: &ID3D12Device) {
    // SAFETY: live objects of the runtime, and ours take the arguments of what they stand for.
    unsafe {
        DEVICES.watch(device.as_raw(), &[
            (offset_of!(ID3D12Device_Vtbl, CreateComputePipelineState), create_compute as *const () as usize),
            (offset_of!(ID3D12Device_Vtbl, CreateRootSignature), create_root as *const () as usize),
            (offset_of!(ID3D12Device_Vtbl, CreateCommandList), create_list as *const () as usize),
            (offset_of!(ID3D12Device_Vtbl, CreateShaderResourceView), create_view as *const () as usize),
        ]);
        // One list of each kind, to find the table they have while closed: it is there that they are opened again.
        let mut tables = 0;
        for kind in [D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_LIST_TYPE_COMPUTE] {
            let _ours = Ours::begin();
            let Ok(pool) = device.CreateCommandAllocator::<ID3D12CommandAllocator>(kind) else { continue };
            let Ok(list) = device.CreateCommandList::<_, _, ID3D12GraphicsCommandList>(0, kind, &pool, None) else { continue };
            let _ = list.Close();
            tables += u32::from(CLOSED.watch(list.as_raw(), &[(offset_of!(ID3D12GraphicsCommandList_Vtbl, Reset), reset as *const () as usize)]).is_some());
        }
        if host::begin(device) {
            // One buffer, for the methods all have.
            if let Some((buffer, _)) = host::host().and_then(|h| h.written_buffer(256)) {
                let methods = [(offset_of!(ID3D12Resource_Vtbl, Map), map as *const () as usize), (offset_of!(ID3D12Object_Vtbl, SetName), name_buffer as *const () as usize)];
                BUFFERS.watch(buffer.as_raw(), &methods);
            }
            tracing::info!(tables, "the host's device is watched");
            part::ready();
        }
    }
}
/// The methods of an open list that lead to ours, in the order of their numbers below.
type L = ID3D12GraphicsCommandList4_Vtbl;
type L0 = ID3D12GraphicsCommandList_Vtbl;
fn mine() -> &'static [(usize, usize); METHODS] {
    static MINE: std::sync::OnceLock<[(usize, usize); METHODS]> = std::sync::OnceLock::new();
    MINE.get_or_init(|| {
        [
            (offset_of!(L0, SetPipelineState), set_pipeline as *const () as usize),
            (offset_of!(L0, Dispatch), dispatch as *const () as usize),
            (offset_of!(L0, ExecuteIndirect), indirect as *const () as usize),
            (offset_of!(L0, SetDescriptorHeaps), set_heaps as *const () as usize),
            (offset_of!(L0, SetComputeRootSignature), set_root as *const () as usize),
            (offset_of!(L0, SetComputeRootDescriptorTable), set_table as *const () as usize),
            (offset_of!(L0, SetComputeRoot32BitConstant), set_constant as *const () as usize),
            (offset_of!(L0, SetComputeRoot32BitConstants), set_constants as *const () as usize),
            (offset_of!(L0, SetComputeRootConstantBufferView), set_cbv as *const () as usize),
            (offset_of!(L0, SetComputeRootShaderResourceView), set_srv as *const () as usize),
            (offset_of!(L0, SetComputeRootUnorderedAccessView), set_uav as *const () as usize),
            (offset_of!(L0, ClearState), clear_state as *const () as usize),
            (offset_of!(L, BuildRaytracingAccelerationStructure), build as *const () as usize),
            (offset_of!(L0, DrawInstanced), draw as *const () as usize),
            (offset_of!(L0, DrawIndexedInstanced), draw_indexed as *const () as usize),
            (offset_of!(L0, SetGraphicsRootSignature), set_draw_root as *const () as usize),
            (offset_of!(L0, SetGraphicsRootDescriptorTable), set_draw_table as *const () as usize),
            (offset_of!(L0, SetGraphicsRoot32BitConstant), set_draw_constant as *const () as usize),
            (offset_of!(L0, SetGraphicsRoot32BitConstants), set_draw_constants as *const () as usize),
            (offset_of!(L0, SetGraphicsRootShaderResourceView), set_draw_view as *const () as usize),
            (offset_of!(L0, SetGraphicsRootConstantBufferView), set_draw_cbv as *const () as usize),
        ]
    })
}
/// The host opened a list, new or used before: from here on its methods lead to ours.
/// # Safety
/// It is open, and of this thread.
unsafe fn opened(list: This, pipeline: This) {
    // SAFETY: the caller's.
    unsafe {
        let Some(s) = list::state(list) else { return };
        if s.serial == 0 || pipeline.is_null() {
            let l = root::borrow::<ID3D12GraphicsCommandList>(list as usize);
            s.compute = l.GetType() == D3D12_COMMAND_LIST_TYPE_COMPUTE;
        }
        s.begin(s.compute, pipeline as usize);
        if list::adopt(list, mine()) {
            OPENED.fetch_add(1, Relaxed);
        }
    }
}

crate::methods! { $ DEVICES;
    0 create_compute(this, desc: *const D3D12_COMPUTE_PIPELINE_STATE_DESC, id: *const GUID, out: *mut This) -> HRESULT {
        let r = old!(desc, id, out);
        // SAFETY: the host's own arguments, after a call that took them.
        unsafe {
            if r.is_ok() && !list::ours() && !out.is_null() && !(*out).is_null() {
                HOST_PIPELINES.fetch_add(1, Relaxed);
                root::pipeline_made(*out as usize, std::ptr::read((&raw const (*desc).pRootSignature).cast::<usize>()));
                let code = (*desc).CS;
                root::program(*out as usize, std::slice::from_raw_parts(code.pShaderBytecode.cast(), code.BytecodeLength));
                static ONCE: std::sync::Once = std::sync::Once::new();
                // It may be named through either face of it: each has a table of its own.
                ONCE.call_once(|| {
                    let name = [(offset_of!(ID3D12Object_Vtbl, SetName), set_name as *const () as usize)];
                    PIPELINES.watch(*out, &name);
                    if let Ok(face) = root::borrow::<ID3D12PipelineState>(*out as usize).cast::<ID3D12Object>() {
                        PIPELINES.watch(face.as_raw(), &name);
                    }
                });
            }
        }
        r
    }
    1 create_root(this, node: u32, bytes: *const c_void, size: usize, id: *const GUID, out: *mut This) -> HRESULT {
        let r = old!(node, bytes, size, id, out);
        // SAFETY: as above.
        unsafe {
            if r.is_ok() && !list::ours() && !out.is_null() && !(*out).is_null() {
                HOST_ROOTS.fetch_add(1, Relaxed);
                root::written(*out as usize, std::slice::from_raw_parts(bytes.cast(), size));
            }
        }
        r
    }
    2 create_list(this, node: u32, kind: D3D12_COMMAND_LIST_TYPE, pool: This, pipeline: This, id: *const GUID, out: *mut This) -> HRESULT {
        let r = old!(node, kind, pool, pipeline, id, out);
        // SAFETY: as above; a new list is open, and of the thread that made it.
        unsafe {
            if r.is_ok() && !list::ours() && !out.is_null() && !(*out).is_null() && matches!(kind, D3D12_COMMAND_LIST_TYPE_DIRECT | D3D12_COMMAND_LIST_TYPE_COMPUTE) {
                opened(*out, pipeline);
            }
        }
        r
    }
    3 create_view(this, of: This, desc: *const D3D12_SHADER_RESOURCE_VIEW_DESC, place: D3D12_CPU_DESCRIPTOR_HANDLE) {
        // SAFETY: the host's own arguments.
        if crate::numbers::here() && !desc.is_null() && unsafe { (*desc).ViewDimension } == D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE {
            crate::rt::viewed(place.ptr, unsafe { (*desc).Anonymous.RaytracingAccelerationStructure.Location });
        }
        old!(of, desc, place);
    }
}

crate::methods! { $ BUFFERS;
    0 map(this, part: u32, read: *const D3D12_RANGE, out: *mut *mut c_void) -> HRESULT {
        let r = old!(part, read, out);
        if r.is_ok() && !out.is_null() {
            // SAFETY: a live buffer or texture of the runtime, after a call that took these arguments.
            unsafe {
                let one = root::borrow::<ID3D12Resource>(this as usize);
                let desc = one.GetDesc();
                if desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER {
                    crate::numbers::note_mapped(one.GetGPUVirtualAddress(), desc.Width, *out as usize);
                }
            }
        }
        r
    }
    1 name_buffer(this, name: PCWSTR) -> HRESULT {
        if !name.is_null() {
            // SAFETY: a text with an end, as the call wants it; and as above.
            let text = String::from_utf16_lossy(unsafe { name.as_wide() });
            crate::rt::named(&text, || unsafe { root::borrow::<ID3D12Resource>(this as usize).GetGPUVirtualAddress() });
        }
        old!(name)
    }
}

crate::methods! { $ PIPELINES;
    0 set_name(this, name: PCWSTR) -> HRESULT {
        NAMED.fetch_add(1, Relaxed);
        if !name.is_null() {
            // SAFETY: a text with an end, as the call wants it.
            let text = String::from_utf16_lossy(unsafe { name.as_wide() });
            static FIRST: std::sync::Once = std::sync::Once::new();
            FIRST.call_once(|| tracing::info!(name = text, "how the host names a pipeline"));
            // SAFETY: a live object of the runtime. Its other faces are other addresses.
            let face = unsafe { root::borrow::<ID3D12Object>(this as usize) };
            let Ok(pipeline) = face.cast::<ID3D12PipelineState>() else { return old!(name) };
            let pipeline = pipeline.as_raw() as usize;
            let code = root::program_of(pipeline);
            // (One that draws has no program there.)
            if code.is_none() {
                match drawn::wants(&text) {
                    Some(hash) => root::draws(pipeline, hash),
                    None => root::gone(pipeline),
                }
            }
            if let Some(hash) = part::wants(&text) {
                match root::pipeline_named(pipeline, hash, code.unwrap_or_default()) {
                    Ok(pass) if pass.kin.is_some() => {}
                    Ok(pass) => {
                        let nth = FOUND.fetch_add(1, Relaxed) + 1;
                        tracing::info!(nth, hash, arguments = pass.params.len(), ours = pass.wide.is_some(), "a pass of the title's");
                    }
                    Err(why) => tracing::warn!(hash, "a pass of the title's {why}"),
                }
            }
        }
        old!(name)
    }
}

crate::methods! { $ CLOSED;
    0 reset(this, pool: This, pipeline: This) -> HRESULT {
        let r = old!(pool, pipeline);
        if r.is_ok() && !list::ours() {
            // SAFETY: the host opened it on this thread, to record into it.
            unsafe { opened(this, pipeline) };
        }
        r
    }
}

crate::methods! { $ LISTS;
    0 set_pipeline(this, pipeline: This) {
        old!(pipeline);
        // SAFETY: the host records into it now, on this thread. (And so below.)
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.pipeline(pipeline as usize);
        }
    }
    1 dispatch(this, x: u32, y: u32, z: u32) {
        around(this, &mut || old!(x, y, z));
    }
    2 indirect(this, what: This, most: u32, from: This, offset: u64, count: This, count_at: u64) {
        around(this, &mut || old!(what, most, from, offset, count, count_at));
    }
    3 set_heaps(this, many: u32, heaps: *const This) {
        old!(many, heaps);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            let mut now = [0; 2];
            for (i, now) in now.iter_mut().enumerate().take(many as usize) {
                // SAFETY: that many are there.
                *now = unsafe { *heaps.add(i) } as usize;
            }
            s.set_heaps(now);
        }
    }
    4 set_root(this, root: This) {
        old!(root);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.root(root as usize);
        }
    }
    5 set_table(this, number: u32, table: D3D12_GPU_DESCRIPTOR_HANDLE) {
        old!(number, table);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.set(number, Kind::Table, table.ptr);
        }
    }
    6 set_constant(this, number: u32, value: u32, offset: u32) {
        old!(number, value, offset);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.constants(number, &[value], offset);
            if s.told(number, value, offset) && s.whole() && let Some(pass) = s.pass {
                // SAFETY: as above.
                let list = unsafe { List::new(this, s) };
                part::last(&list, pass);
                let again = list.again.get();
                drop(list);
                if again {
                    s.hold();
                }
            }
        }
    }
    7 set_constants(this, number: u32, many: u32, from: *const u32, offset: u32) {
        old!(number, many, from, offset);
        if !list::ours() && many != 0 && let Some(s) = unsafe { list::state(this) } {
            // SAFETY: that many words are there.
            s.constants(number, unsafe { std::slice::from_raw_parts(from, many as usize) }, offset);
        }
    }
    8 set_cbv(this, number: u32, address: u64) {
        old!(number, address);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.set(number, Kind::Cbv, address);
        }
    }
    9 set_srv(this, number: u32, address: u64) {
        old!(number, address);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.set(number, Kind::Srv, address);
        }
    }
    10 set_uav(this, number: u32, address: u64) {
        old!(number, address);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.set(number, Kind::Uav, address);
        }
    }
    11 clear_state(this, pipeline: This) {
        old!(pipeline);
        if let Some(s) = unsafe { list::state(this) } {
            let (serial, compute) = (s.serial, s.compute);
            s.begin(compute, pipeline as usize);
            s.serial = serial;
        }
    }
    12 build(this, desc: *const D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC, many: u32, about: *const c_void) {
        old!(desc, many, about);
        if crate::numbers::here() && !desc.is_null() {
            // SAFETY: the host's own arguments.
            unsafe {
                if (*desc).Inputs.Type == D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL {
                    crate::rt::built((*desc).DestAccelerationStructureData, (*desc).Inputs.Anonymous.InstanceDescs);
                }
            }
        }
    }
    13 draw(this, points: u32, many: u32, first: u32, first_one: u32) {
        lamps(this, many);
        old!(points, many, first, first_one);
    }
    14 draw_indexed(this, points: u32, many: u32, first: u32, base: i32, first_one: u32) {
        lamps(this, many);
        old!(points, many, first, base, first_one);
    }
    15 set_draw_root(this, root: This) {
        old!(root);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.draw.root(root as usize);
        }
    }
    16 set_draw_table(this, number: u32, table: D3D12_GPU_DESCRIPTOR_HANDLE) {
        old!(number, table);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.draw.table(number, table.ptr);
        }
    }
    17 set_draw_constant(this, number: u32, value: u32, offset: u32) {
        old!(number, value, offset);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.draw.words(number, &[value], offset);
        }
    }
    18 set_draw_constants(this, number: u32, many: u32, from: *const u32, offset: u32) {
        old!(number, many, from, offset);
        if !list::ours() && many != 0 && let Some(s) = unsafe { list::state(this) } && s.draw.places.is_some() {
            // SAFETY: that many words are there.
            s.draw.words(number, unsafe { std::slice::from_raw_parts(from, many as usize) }, offset);
        }
    }
    19 set_draw_view(this, number: u32, address: u64) {
        old!(number, address);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.draw.view(number, address);
        }
    }
    20 set_draw_cbv(this, number: u32, address: u64) {
        old!(number, address);
        if !list::ours() && let Some(s) = unsafe { list::state(this) } {
            s.draw.constants(number, address);
        }
    }
}

/// Before each draw of the host's: whether it is one of lamps.
#[inline]
fn lamps(this: This, many: u32) {
    if list::ours() {
        return;
    }
    // SAFETY: the host records into it now, on this thread.
    if let Some(s) = unsafe { list::state(this) }
        && let Some(pass) = s.pass
        && pass.draws
    {
        drawn::drawn(&unsafe { List::new(this, s) }, s, pass.hash, many);
    }
}

/// One dispatch of the host's, and what ours adds to it.
#[inline]
fn around(this: This, title: &mut dyn FnMut()) {
    DISPATCHES.fetch_add(1, Relaxed);
    if list::ours() {
        return title();
    }
    // SAFETY: the host records into it now, on this thread.
    let Some(s) = (unsafe { list::state(this) }) else { return title() };
    if s.pass.is_some_and(|p| p.draws) {
        // Lamps whose number only the card knows: not read.
        drawn::MANY[4].fetch_add(1, Relaxed);
        return title();
    }
    let Some(pass) = s.pass.filter(|_| s.whole()) else {
        crate::numbers::seen(s);
        crate::full_pt::note_other(s.serial, || (root::program_at(s.pipeline), s.pass.map(|p| p.hash), s.whole()));
        title();
        // SAFETY: as above.
        return unsafe { list::once_more(this, s, part::again) };
    };
    if let Some(map) = &pass.kin {
        crate::numbers::learn(map, s);
        return title();
    }
    if let Part::Next(number, at) = s.part {
        s.part = Part::More(number, at);
        if !pass.parts.swap(true, Relaxed) {
            tracing::info!(hash = pass.hash, "the host dispatches a pass in parts");
        }
        // SAFETY: as above.
        return part::further(&unsafe { List::new(this, s) }, pass, title);
    }
    let waits = pass.parts.load(Relaxed);
    s.part = Part::Made { waits };
    let goes = {
        // SAFETY: as above.
        let list = unsafe { List::new(this, s) };
        part::before(&list, pass)
    };
    if goes {
        title();
    }
    // SAFETY: as above.
    let list = unsafe { List::new(this, s) };
    part::after(&list, pass, !waits);
    let again = list.again.get();
    drop(list);
    if again {
        s.hold();
    }
}

/// Makes a compute pipeline of ours, unseen by the watch.
pub fn compute(root: &ID3D12RootSignature, code: &[u8]) -> windows::core::Result<ID3D12PipelineState> {
    let _ours = Ours::begin();
    let device = &host::host().ok_or_else(windows::core::Error::empty)?.device;
    // SAFETY: the description borrows the live root and code for the call.
    unsafe {
        device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(root),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
            ..Default::default()
        })
    }
}
/// A barrier for all that passes write.
pub fn everything() -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 { UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: ManuallyDrop::new(None) }) },
    }
}
