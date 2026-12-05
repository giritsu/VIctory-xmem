//! First uploads of textures picked by index on a copy queue of their own:
//! read, detiled and copied by threads of ours as
//! soon as the texture pass has made them, and the slots that wait for them
//! shown when the copy has run. Recorded into the pass's list, as every other
//! upload is, the copy ran with the frame that needs it, so a slot that shows
//! its texture only after its upload
//! was black or grey in that frame, and in the next.
//!
//! Only a texture that no list has used is taken: made in the last second,
//! in the common state, and never asked for an upload before
//! ([`crate::resource::HostTexture::ahead`]). It stays in the common state
//! (a copy queue's copies leave it there), from which the card's shaders read
//! it as any texture.

use std::collections::VecDeque;
use std::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed},
};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use super::Staging;
use crate::object::This;
use crate::resource::HostTexture;

/// [`HostTexture::ahead`]: no upload was asked for yet; one is on its way
/// here; it has run; one was recorded into a list.
pub(crate) const NONE: u8 = 0;
const PENDING: u8 = 1;
const DONE: u8 = 2;
pub(crate) const LISTED: u8 = 3;

/// Bytes of title memory on their way at most: past it uploads go into the
/// lists, as before.
const MOST: u64 = 192 << 20;
/// Bytes and textures of one normal submission at most.
const BATCH: (u64, usize) = (8 << 20, 32);
/// Micro-batch cap for urgent overflow GPU Virtual Texture tiles: keeps
/// parallel 4-worker copy-queue latency to ~2–6 ms instead of 25–180 ms.
const URGENT_BATCH: (u64, usize) = (2 << 20, 8);

/// An upload on its way.
pub(crate) struct Job {
    staging: Arc<Staging>,
    copy: Arc<HostTexture>,
    asked: crate::clock::Instant,
    /// True when updating an already-uploaded BC1-BC7 texture (`DONE -> PENDING`).
    reupload: bool,
    /// What to do when it has run; `None`: it has.
    then: Mutex<Option<Vec<Box<dyn FnOnce() + Send>>>>,
}

impl Job {
    /// Calls `f` when the copy has run: now if it has.
    pub(crate) fn then(&self, f: impl FnOnce() + Send + 'static) {
        let mut then = self.then.lock().unwrap_or_else(|e| e.into_inner());
        match then.as_mut() {
            Some(then) => then.push(Box::new(f)),
            None => {
                drop(then);
                f();
            }
        }
    }
}

/// What a texture asked for here gets.
pub(crate) enum Taken {
    /// A job of its own, to be [`send`] once what follows it is added.
    New(Arc<Job>),
    /// One already on its way, or that has run.
    Known(Arc<Job>),
}

struct Queues {
    urgent: VecDeque<Arc<Job>>,
    normal: VecDeque<Arc<Job>>,
}

impl Queues {
    const fn new() -> Self {
        Queues {
            urgent: VecDeque::new(),
            normal: VecDeque::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.urgent.is_empty() && self.normal.is_empty()
    }

    fn pop_batch(&mut self, out: &mut Vec<Arc<Job>>) {
        let (src, (max_bytes, max_jobs)) = if !self.urgent.is_empty() {
            (&mut self.urgent, URGENT_BATCH)
        } else {
            (&mut self.normal, BATCH)
        };
        let mut bytes = 0u64;
        while bytes < max_bytes
            && out.len() < max_jobs
            && let Some(job) = src.pop_front()
        {
            bytes += job.staging.read as u64;
            out.push(job);
        }
    }
}

static QUEUE: (Mutex<Queues>, Condvar) = (Mutex::new(Queues::new()), Condvar::new());
/// Those on their way, by host copy ([`HostTexture::serial`]).
static ON_THEIR_WAY: Mutex<Vec<(u64, Arc<Job>)>> = Mutex::new(Vec::new());
static LANDED: Condvar = Condvar::new();
static BYTES: AtomicU64 = AtomicU64::new(0);
/// Since the start: uploads, bytes, microseconds from the asking until the
/// copy had run, the longest; askings turned down; waits of lists; urgent
/// overflow GPU VT jobs sent.
static STATS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

/// Whether BC1-BC7 world-texture re-uploads (`written_under`, `DONE -> PENDING`)
/// may also run asynchronously on the copy queue (`VICTORY_AHEAD_REUPLOAD`, default on).
fn reupload_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("VICTORY_AHEAD_REUPLOAD")
            .ok()
            .is_some_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false"))
    })
}

/// Block-compressed DXGI formats (BC1..BC7): carry no DCC metadata on RDNA3/RADV,
/// so copy-queue updates in `COMMON` cannot corrupt DCC while shaders sample them.
fn is_bc_format(format: u32) -> bool {
    matches!(format, 70..=84 | 94..=99)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    First,
    Reupload,
    GpuVt,
}

/// Takes the first upload (or sharper-mip `shows_other` upload) of `resource`'s
/// levels from `first` on, `there` of whose bytes are mapped (`u64::MAX`: not
/// known). `None`: the list's.
pub(crate) fn take(resource: This, first: u32, there: u64) -> Option<Taken> {
    claim(resource, first, there, Mode::First)
}

/// Takes an async re-upload (`written_under`) of an already-uploaded BC1-BC7
/// world texture whose previous upload also ran here (`DONE -> PENDING`).
pub(crate) fn take_reupload(resource: This, first: u32, there: u64) -> Option<Taken> {
    if !reupload_enabled() {
        return None;
    }
    claim(resource, first, there, Mode::Reupload)
}

/// Takes an overflow GPU-written BC1-BC7 Virtual Texture tile (`DONE | LISTED -> PENDING`)
/// once its GPU shader write has landed (`!placed_write_in_flight`), so massive
/// 200–450 tile/frame driving waves drain in parallel across the 4 copy-queue
/// workers instead of being dropped or starving the world streaming queue.
pub(crate) fn take_gpu_vt(resource: This, first: u32, there: u64) -> Option<Taken> {
    claim(resource, first, there, Mode::GpuVt)
}

fn claim(resource: This, first: u32, there: u64, mode: Mode) -> Option<Taken> {
    workers()?;
    let turned_down = || {
        STATS[4].fetch_add(1, Relaxed);
        None
    };
    let copy = crate::resource::host_copy(resource)?;
    if copy.ahead.load(Acquire) == PENDING {
        let way = ON_THEIR_WAY.lock().unwrap_or_else(|e| e.into_inner());
        return way
            .iter()
            .find(|(serial, _)| *serial == copy.serial)
            .map(|(_, job)| Taken::Known(job.clone()));
    }
    let most = MOST;
    if BYTES.load(Relaxed) >= most
        || copy.flags() & 0x7 != 0
        || copy.state.load(Relaxed) != 0
        || copy.gpu_written.recorded.load(Relaxed) != 0
        || copy.gpu_written.submitted.load(Relaxed) != 0
        || super::host_wrote(resource as usize)
        || super::resource_has_copy_origin(resource)
        || crate::resource::alias_of(resource).is_some()
    {
        return turned_down();
    }
    let (restore, reupload) = match mode {
        Mode::Reupload => {
            // SAFETY: live D3D12 resource.
            let fmt = unsafe { copy.texture.GetDesc().Format.0 as u32 };
            if !is_bc_format(fmt) || crate::pool::begun_before(&copy.texture).is_some() {
                return turned_down();
            }
            if copy
                .ahead
                .compare_exchange(DONE, PENDING, AcqRel, Relaxed)
                .is_err()
            {
                return turned_down();
            }
            (DONE, true)
        }
        Mode::GpuVt => {
            // SAFETY: live D3D12 resource.
            let fmt = unsafe { copy.texture.GetDesc().Format.0 as u32 };
            if !is_bc_format(fmt) || crate::pool::begun_before(&copy.texture).is_some() {
                return turned_down();
            }
            let prev = loop {
                let cur = copy.ahead.load(Acquire);
                if cur != NONE && cur != DONE && cur != LISTED {
                    return turned_down();
                }
                if copy
                    .ahead
                    .compare_exchange_weak(cur, PENDING, AcqRel, Relaxed)
                    .is_ok()
                {
                    break cur;
                }
            };
            (prev, true)
        }
        Mode::First => {
            if copy
                .holds
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
                || !crate::pool::fresh(&copy.texture)
            {
                return turned_down();
            }
            if copy
                .ahead
                .compare_exchange(NONE, PENDING, AcqRel, Relaxed)
                .is_err()
            {
                return turned_down();
            }
            (NONE, false)
        }
    };
    super::PICKING.set(Some(there));
    let staging = super::staging(resource, &copy, first);
    super::PICKING.set(None);
    let Some(staging) = staging else {
        // Staging was temporarily refused/deferred by residency: keep eligible
        // for a later frame instead of banning to `LISTED`.
        let _ = copy.ahead.compare_exchange(PENDING, restore, AcqRel, Relaxed);
        return turned_down();
    };
    if !(staging.first == staging.level0
        && !staging.uploaded.load(Relaxed)
        && staging.once.load(Relaxed))
    {
        let fallback = if reupload { restore } else { LISTED };
        let _ = copy.ahead.compare_exchange(PENDING, fallback, AcqRel, Relaxed);
        if mode == Mode::GpuVt {
            super::unstage(resource);
        }
        return turned_down();
    }
    // Never read title memory from the background copy queue while an in-flight
    // GPU shader (`PLACED_WRITES`, e.g. CS_CompressBC7 / CS_CopyTile2D) is still
    // writing to it: let the direct-queue path synchronize via `reads_under_placed`.
    if crate::host::placed_write_in_flight(staging.memory as usize, staging.read) {
        let _ = copy.ahead.compare_exchange(PENDING, restore, AcqRel, Relaxed);
        super::unstage(resource);
        return turned_down();
    }
    staging.expected.store(
        if there == u64::MAX {
            super::mapped_bytes(staging.memory, staging.read)
        } else {
            there
        },
        Relaxed,
    );
    let job = Arc::new(Job {
        staging,
        copy,
        asked: crate::clock::Instant::now(),
        reupload,
        then: Mutex::new(Some(Vec::new())),
    });
    BYTES.fetch_add(job.staging.read as u64, Relaxed);
    ON_THEIR_WAY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((job.copy.serial, job.clone()));
    Some(Taken::New(job))
}

/// Sends a job of [`take`] on its way.
pub(crate) fn send(job: &Arc<Job>) {
    QUEUE
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .normal
        .push_back(job.clone());
    QUEUE.1.notify_one();
}

/// Sends an urgent overflow GPU VT job to the front fast-lane so workers drain
/// it in small micro-batches ahead of regular world streaming.
pub(crate) fn send_urgent(job: &Arc<Job>) {
    STATS[6].fetch_add(1, Relaxed);
    QUEUE
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .urgent
        .push_back(job.clone());
    QUEUE.1.notify_one();
}

/// A list is about to record an upload into `copy`: one on its way here runs
/// first, and no other is taken after it.
pub(crate) fn listed(copy: &HostTexture) {
    let prev = copy.ahead.swap(LISTED, AcqRel);
    if prev != PENDING {
        return;
    }
    STATS[5].fetch_add(1, Relaxed);
    let mut way = ON_THEIR_WAY.lock().unwrap_or_else(|e| e.into_inner());
    let started = crate::clock::Instant::now();
    while way.iter().any(|(serial, _)| *serial == copy.serial)
        && started.elapsed().as_millis() < 1000
    {
        way = LANDED
            .wait_timeout(way, std::time::Duration::from_millis(50))
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
}

/// The copy queue and its threads, made on first use.
fn workers() -> Option<&'static ID3D12CommandQueue> {
    /// Free-threaded.
    struct Queue(ID3D12CommandQueue);
    // SAFETY: a command queue is free-threaded.
    unsafe impl Send for Queue {}
    // SAFETY: as above.
    unsafe impl Sync for Queue {}
    static WORKERS: OnceLock<Option<Queue>> = OnceLock::new();
    WORKERS
        .get_or_init(|| {
            let host = crate::host::host()?;
            // SAFETY: plain object creation.
            let queue: ID3D12CommandQueue = unsafe {
                host.device
                    .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                        Type: D3D12_COMMAND_LIST_TYPE_COPY,
                        ..Default::default()
                    })
                    .ok()?
            };
            for n in 0..4 {
                let worker = Worker::new(&host.device, queue.clone()).ok()?;
                std::thread::Builder::new()
                    .name(format!("uploads ahead {n}"))
                    .spawn(move || worker.work())
                    .ok()?;
            }
            Some(Queue(queue))
        })
        .as_ref()
        .map(|q| &q.0)
}

struct Worker {
    queue: ID3D12CommandQueue,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    fence: ID3D12Fence,
}

// SAFETY: a worker's objects are its thread's own; the queue is free-threaded.
unsafe impl Send for Worker {}

impl Worker {
    fn new(device: &ID3D12Device, queue: ID3D12CommandQueue) -> windows::core::Result<Worker> {
        // SAFETY: plain object creation.
        unsafe {
            let allocator: ID3D12CommandAllocator =
                device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &allocator, None)?;
            list.Close()?;
            Ok(Worker {
                queue,
                allocator,
                list,
                fence: device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?,
            })
        }
    }

    fn work(self) {
        let mut value = 0;
        loop {
            let mut jobs = Vec::new();
            {
                let mut queue = QUEUE.0.lock().unwrap_or_else(|e| e.into_inner());
                while queue.is_empty() {
                    queue = QUEUE.1.wait(queue).unwrap_or_else(|e| e.into_inner());
                }
                queue.pop_batch(&mut jobs);
            }
            value += 1;
            if let Err(e) = self.copy(&jobs, value) {
                tracing::warn!(error = %e, "uploads ahead did not run");
            }
            finish(jobs);
        }
    }

    fn copy(&self, jobs: &[Arc<Job>], value: u64) -> windows::core::Result<()> {
        let mut any = false;
        for job in jobs {
            if job.reupload {
                job.staging.dirty.store(false, Relaxed);
            }
            job.staging.refresh();
            if !job.reupload || job.staging.dirty.load(Acquire) {
                any = true;
            }
        }
        if !any {
            return Ok(());
        }
        // SAFETY: this worker's allocator and list, whose last submission has
        // run; the jobs hold what the list names until after the wait.
        unsafe {
            self.allocator.Reset()?;
            self.list.Reset(&self.allocator, None)?;
            for job in jobs {
                if !job.reupload || job.staging.dirty.load(Acquire) {
                    job.record(&self.list);
                }
            }
            self.list.Close()?;
            let sent = crate::clock::Instant::now();
            self.queue.ExecuteCommandLists(&[Some(self.list.cast()?)]);
            self.queue.Signal(&self.fence, value)?;
            // (Without an event: this waits.)
            self.fence
                .SetEventOnCompletion(value, windows::Win32::Foundation::HANDLE::default())?;
            if super::ledger::on() {
                super::ledger::batch(sent.elapsed().as_micros() as u64);
                for job in jobs {
                    if !job.reupload || job.staging.dirty.load(Acquire) {
                        super::ledger::recorded(
                            super::ledger::AHEAD,
                            job.staging.bytes,
                            job.staging.footprints.len() as u64,
                        );
                    }
                }
            }
        }
        Ok(())
    }
}

impl Job {
    /// # Safety
    /// `list` is an open copy list, and the job lives until it has run.
    unsafe fn record(&self, list: &ID3D12GraphicsCommandList) {
        let (s, texture) = (&self.staging, &self.copy.texture);
        for (i, footprint) in s.footprints.iter().enumerate() {
            let to = D3D12_TEXTURE_COPY_LOCATION {
                // SAFETY: a borrowed pointer the location never releases.
                pResource: unsafe { std::mem::transmute_copy(texture) },
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: s.first - s.level0 + i as u32,
                },
            };
            let from = D3D12_TEXTURE_COPY_LOCATION {
                // SAFETY: as above.
                pResource: unsafe { std::mem::transmute_copy(&s.buffer) },
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: s.base + footprint.Offset,
                        ..*footprint
                    },
                },
            };
            // SAFETY: the caller's.
            unsafe { list.CopyTextureRegion(&to, 0, 0, 0, &from, None) };
        }
    }
}

/// The jobs' copies have run.
fn finish(jobs: Vec<Arc<Job>>) {
    for job in &jobs {
        let ran = !job.reupload || job.staging.dirty.load(Acquire);
        job.staging.uploaded.store(true, Relaxed);
        job.staging.dirty.store(false, Relaxed);
        if ran {
            job.staging.note_held();
            if job.staging.first == job.staging.level0 && job.copy.grown.swap(false, Relaxed) {
                crate::descriptor::host::levels_changed_now(job.staging.memory as u64);
            }
        }
        // Preserve `LISTED` if a direct-queue list claimed this texture while
        // the copy job was in flight.
        let _ = job.copy.ahead.compare_exchange(PENDING, DONE, AcqRel, Relaxed);
        if ran && super::ledger::on() {
            super::ledger::filled(&job.staging);
        }
        BYTES.fetch_sub(job.staging.read as u64, Relaxed);
    }
    {
        let mut way = ON_THEIR_WAY.lock().unwrap_or_else(|e| e.into_inner());
        way.retain(|(serial, _)| !jobs.iter().any(|job| job.copy.serial == *serial));
        LANDED.notify_all();
    }
    for job in &jobs {
        let us = job.asked.elapsed().as_micros() as u64;
        let n = STATS[0].fetch_add(1, Relaxed) + 1;
        let bytes = STATS[1].fetch_add(job.staging.read as u64, Relaxed) + job.staging.read as u64;
        let all = STATS[2].fetch_add(us, Relaxed) + us;
        let most = STATS[3].fetch_max(us, Relaxed).max(us);
        if n == 1 || n.is_multiple_of(5000) {
            tracing::info!(
                "textures uploaded ahead of the lists, since the start: {n}, {} MB, {:.1} ms from the asking until they were there, the longest {:.0}; {} turned down, {} waited for by lists, {} urgent",
                bytes >> 20,
                all as f64 / n as f64 / 1e3,
                most as f64 / 1e3,
                STATS[4].load(Relaxed),
                STATS[5].load(Relaxed),
                STATS[6].load(Relaxed)
            );
        }
        let then = job.then.lock().unwrap_or_else(|e| e.into_inner()).take();
        for f in then.into_iter().flatten() {
            f();
        }
    }
    crate::descriptor::host::flip_now();
}

/// Whether `resource`'s host copy was filled here: no list still brings what
/// it shows.
pub(crate) fn there(resource: This) -> bool {
    crate::resource::made_copy(resource).is_some_and(|copy| copy.ahead.load(Relaxed) == DONE)
}

/// The state of [`HostTexture::ahead`] of a new host copy.
pub(crate) fn fresh() -> AtomicU8 {
    AtomicU8::new(NONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bc_format_filter_matches_only_block_compressed() {
        for bc in [70, 71, 72, 74, 77, 78, 80, 83, 84, 95, 96, 98, 99] {
            assert!(is_bc_format(bc), "expected BC format {bc}");
        }
        for non_bc in [0, 28, 29, 45, 61, 65, 69, 85, 87, 93, 100] {
            assert!(!is_bc_format(non_bc), "unexpected non-BC format {non_bc}");
        }
    }

    /// The texels of a placed texture arrive by the copy queue, all levels of
    /// them, and what waits for them is called then; a second asking finds the
    /// first on its way, and a later one is the list's.
    #[test]
    fn a_placed_texture_is_filled_ahead_of_the_lists() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc,
        };
        let Some(host) = crate::host::host() else {
            return;
        };
        // 256x256 BC7, nine levels.
        let desc = [3u32, 0, 0, 0, 256, 0, 256, 0x9_0001, 98, 1, 0, 0x105, 0, 0];
        let whole = crate::resource::placed_bytes(&desc).unwrap() as usize;
        // SAFETY: memory of our own that stays.
        let at = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                whole,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            )
        }
        .cast::<u8>();
        // SAFETY: as above.
        unsafe { (0..whole).for_each(|i| at.add(i).write((i * 13 + i / 509) as u8)) };
        let lease = crate::resource::texture_at(at as u64, &desc).unwrap();
        let texture = lease.this();
        crate::resource::want_level(texture, 0);
        let copy = crate::resource::host_copy(texture).unwrap();
        if !crate::pool::fresh(&copy.texture) {
            return;
        }
        assert!(!there(texture));
        let Some(Taken::New(job)) = claim(texture, 0, u64::MAX, Mode::First) else {
            panic!("not taken")
        };
        let (told, heard) = std::sync::mpsc::channel();
        let also = told.clone();
        let Some(Taken::Known(same)) = claim(texture, 0, u64::MAX, Mode::First) else {
            panic!("not known")
        };
        assert!(Arc::ptr_eq(&job, &same));
        job.then(move || told.send(1).unwrap());
        same.then(move || also.send(2).unwrap());
        send(&job);
        let wait = std::time::Duration::from_secs(20);
        assert_eq!(
            (heard.recv_timeout(wait), heard.recv_timeout(wait)),
            (Ok(1), Ok(2))
        );
        assert!(there(texture) && claim(texture, 0, u64::MAX, Mode::First).is_none());
        // Level 0 as the card has it, and as the layout says.
        let layout = crate::resource::texture_memory(texture)
            .and_then(|(_, d)| {
                crate::resource::texture_layout(&d).map(|t| t.planes[0].layout.clone())
            })
            .unwrap();
        let (pitch, rows) = (1024usize, 64usize);
        let mut expected = vec![0u8; pitch * rows];
        // SAFETY: the memory above.
        let tiled = unsafe { std::slice::from_raw_parts(at, whole) };
        layout
            .detile(tiled, 0, 0, &mut expected, pitch, pitch * rows)
            .unwrap();
        let back = host.read_back_buffer((pitch * rows) as u64).unwrap();
        let list = host.new_list().unwrap();
        list.close();
        list.reset();
        let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 0,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT(98),
                Width: 256,
                Height: 256,
                Depth: 1,
                RowPitch: pitch as u32,
            },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(&back) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: footprint,
            },
        };
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(&copy.texture) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        };
        // SAFETY: an open list, live resources; the mapping spans the buffer.
        unsafe {
            list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            list.close();
            host.execute(&[&list]);
            let mut data = std::ptr::null_mut();
            back.Map(0, None, Some(&mut data)).unwrap();
            let seen = std::slice::from_raw_parts(data.cast::<u8>(), pitch * rows);
            assert!(seen == expected.as_slice(), "level 0's blocks");
            back.Unmap(0, None);
        }
    }
}
