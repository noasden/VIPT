//! What the engine asks of the host, as the host's own crate named it: `full_pt.rs` is the same text in both
//! places. Here it is answered from outside.
use crate::list::List;
use std::any::Any;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::Interface;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter1, IDXGIFactory4};

/// Which of the host's pools a buffer would come from; here there is one.
#[derive(Clone, Copy)]
pub enum Pool {
    RayTracing,
}

pub struct Host {
    pub device: ID3D12Device,
}
static HOST: OnceLock<Host> = OnceLock::new();
/// The device that the host draws with: the first it made that is one of a card with ray tracing.
pub fn begin(device: &ID3D12Device) -> bool {
    HOST.set(Host { device: device.clone() }).is_ok()
}
pub fn host() -> Option<&'static Host> {
    HOST.get()
}

fn buffer(size: u64) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size.max(1),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    }
}
impl Host {
    /// The card's own memory in bytes; all there can be if it does not say.
    pub fn memory(&self) -> u64 {
        static BYTES: OnceLock<u64> = OnceLock::new();
        *BYTES.get_or_init(|| {
            // SAFETY: plain questions to the card the device is of.
            let ask = || unsafe {
                let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
                let card: IDXGIAdapter1 = factory.EnumAdapterByLuid(self.device.GetAdapterLuid())?;
                windows::core::Result::Ok(card.GetDesc1()?.DedicatedVideoMemory as u64)
            };
            ask().unwrap_or(u64::MAX)
        })
    }
    /// A buffer in the card's memory that passes write. New memory is all zeros.
    pub fn uav_buffer(&self, _: Pool, size: u64) -> Option<ID3D12Resource> {
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain creation.
        unsafe { self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &buffer(size), D3D12_RESOURCE_STATE_COMMON, None, &mut made) }
            .map_err(|e| tracing::warn!(%e, size, "a buffer in the card's memory could not be made"))
            .ok()?;
        made
    }
    /// A buffer that passes write and this program reads, with where it lies.
    pub fn shared_buffer(&self, _: Pool, size: u64) -> Option<(ID3D12Resource, *mut u8)> {
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_CUSTOM, CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK, MemoryPoolPreference: D3D12_MEMORY_POOL_L0, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        let mut at = std::ptr::null_mut();
        // SAFETY: plain creation; the buffer stays mapped for as long as it lives.
        unsafe {
            self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &buffer(size), D3D12_RESOURCE_STATE_COMMON, None, &mut made).ok()?;
            made.as_ref()?.Map(0, None, Some(&mut at)).ok()?;
        }
        Some((made?, at.cast()))
    }
    /// A buffer that this program writes and passes read, with where it lies.
    pub fn written_buffer(&self, size: u64) -> Option<(ID3D12Resource, *mut u8)> {
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..buffer(size) };
        let mut made: Option<ID3D12Resource> = None;
        let mut at = std::ptr::null_mut();
        // SAFETY: plain creation; the buffer stays mapped for as long as it lives.
        unsafe {
            self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut made).ok()?;
            made.as_ref()?.Map(0, None, Some(&mut at)).ok()?;
        }
        Some((made?, at.cast()))
    }
}

/// The list the host records, while ours is recorded into it.
pub struct HostList<'a> {
    pub list: &'a ID3D12GraphicsCommandList,
    pub compute: bool,
    of: &'a List<'a>,
}
impl<'a> HostList<'a> {
    pub fn new(of: &'a List<'a>) -> Self {
        HostList { list: &of.list, compute: of.state.compute, of }
    }
    pub fn id(&self) -> u64 {
        self.of.id()
    }
    /// The title's arguments on its pass's root signature with ours at the end, and ours.
    pub fn takes(&self, p: &HostPipeline, number: u32, buffer: &ID3D12Resource) {
        // SAFETY: a live buffer.
        self.of.widen(&p.root, number, unsafe { buffer.GetGPUVirtualAddress() });
    }
    /// A root signature of ours comes now: the title's is put back in the end.
    pub fn leaves(&self) {
        self.of.leaves();
    }
    /// What was just recorded goes in once more if the host writes over it (`list::once_more`).
    pub fn goes_over(&self) {
        self.of.again.set(true);
    }
    /// (The host put its own down before the dispatch that brought us here.)
    pub fn flush_pending_barriers(&self) {}
    pub fn note_gpu_work(&self) {}
    /// Keeps `what` until the card is surely done with this list.
    pub fn hold(&self, what: Box<dyn Any + Send>) {
        later(what);
    }
}
static FRAME: AtomicU64 = AtomicU64::new(1);
static HELD: Mutex<Vec<(u64, Box<dyn Any + Send>)>> = Mutex::new(Vec::new());
/// Lets `what` go once the card is surely done with every list there is now.
pub fn later(what: Box<dyn Any + Send>) {
    HELD.lock().unwrap_or_else(|e| e.into_inner()).push((FRAME.load(Relaxed), what));
}
/// Once for each picture made, with the list that makes it.
pub fn frame(list: &ID3D12GraphicsCommandList) {
    reach(list, false);
    FRAME.fetch_add(1, Relaxed);
    let gone: Vec<_> = {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        held.extract_if(.., |(then, _)| passed(*then)).collect()
    };
    drop(gone);
}
/// Now, for [`passed`].
pub fn mark() -> u64 {
    FRAME.load(Relaxed)
}
/// Whether the card is done with every list there was then. It says so itself: a dozen pictures that went by prove
/// nothing, for it can be behind. (Six hundred do, should it never answer.)
pub fn passed(then: u64) -> bool {
    let done = |of: usize| u64::from(REACHED.get().and_then(|r| r.as_ref()).map_or(0, |r| r.read(of)));
    // What is recorded for a picture is in the queue before the next one's end is.
    is_past(then, done(0), done(1), u64::from(ASKED[1].load(Relaxed))) || mark() > then + 600
}
/// `drawn`, `beside`: the last pictures the card reached in the queue that draws and in the one beside it; `asked`: the
/// last one that queue was given to tell of. (One that it is given nothing for any more has nothing left: the
/// drawing waits for it in every picture.)
fn is_past(then: u64, drawn: u64, beside: u64, asked: u64) -> bool {
    drawn >= then + 2 && (beside > then || (asked <= then && beside == asked))
}
/// Where the card writes how far it is.
struct Reached {
    buffer: ID3D12Resource,
    at: usize,
}
impl Reached {
    fn new() -> Option<Reached> {
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..buffer(256) };
        let mut made: Option<ID3D12Resource> = None;
        let mut at = std::ptr::null_mut();
        // SAFETY: plain creation; the buffer is never let go of, and stays mapped.
        unsafe {
            host()?.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut made).ok()?;
            made.as_ref()?.Map(0, None, Some(&mut at)).ok()?;
        }
        Some(Reached { buffer: made?, at: at as usize })
    }
    fn read(&self, of: usize) -> u32 {
        // SAFETY: two words of a mapped buffer, new memory being all zeros; the card writes each whole.
        unsafe { std::ptr::read_volatile((self.at as *const u32).add(of)) }
    }
}
static REACHED: OnceLock<Option<Reached>> = OnceLock::new();
static ASKED: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
/// Has the card write this picture's number once all that comes before in this list's queue is done. Once for each
/// picture and queue is enough. (The first picture is number 1: none is not yet anything.)
pub fn reach(list: &ID3D12GraphicsCommandList, compute: bool) {
    let (of, now) = (usize::from(compute), FRAME.load(Relaxed) as u32);
    if ASKED[of].load(Relaxed) == now {
        return;
    }
    let Some(r) = REACHED.get_or_init(Reached::new) else { return };
    let Ok(list) = list.cast::<ID3D12GraphicsCommandList2>() else { return };
    ASKED[of].store(now, Relaxed);
    // SAFETY: an open list of this thread, and a buffer that is never let go of.
    unsafe {
        let what = D3D12_WRITEBUFFERIMMEDIATE_PARAMETER { Dest: r.buffer.GetGPUVirtualAddress() + of as u64 * 4, Value: now };
        list.WriteBufferImmediate(1, &what, Some(&D3D12_WRITEBUFFERIMMEDIATE_MODE_MARKER_OUT));
    }
}

/// A pipeline of the host's that is a pass of the title's.
pub struct HostPipeline {
    pub compute: bool,
    /// The host's root signature with our argument at its end.
    pub root: ID3D12RootSignature,
    pub stages: [Stage; 1],
}
pub struct Shader {
    pub hash: String,
}
pub struct Stage {
    pub shader: Shader,
    /// The number of our argument in the root signature.
    pub pt_world: Option<u32>,
    /// The registers (`space2`) of the title's textures that have a table each: without them the
    /// program finds its textures through the lists of the title's tables.
    pub promoted_table_srvs: Vec<u32>,
    pub promoted_table_uavs: Vec<u32>,
    /// The title's constants with the sizes are bound to it (`b128`).
    pub sizes: bool,
    /// The build finds the title's views by number (`numbers.rs`).
    pub numbers: bool,
    /// What the host's root signature is made of, by our names.
    pub params: &'static [crate::root::Param],
}

#[cfg(test)]
mod tests {
    use super::is_past;
    #[test]
    fn is_past_when_both_queues_are() {
        // The drawing queue has to be two pictures on; the other one, past that picture.
        assert!(!is_past(5, 6, 9, 9) && is_past(5, 7, 9, 9));
        assert!(!is_past(5, 9, 5, 6) && is_past(5, 9, 6, 9));
        // Nothing was given to the other one since: what it was given last is enough.
        assert!(is_past(5, 9, 5, 5) && is_past(5, 9, 3, 3) && is_past(5, 9, 0, 0));
        assert!(!is_past(5, 9, 3, 4));
        // Nothing answered yet.
        assert!(!is_past(1, 0, 0, 0));
    }
}
