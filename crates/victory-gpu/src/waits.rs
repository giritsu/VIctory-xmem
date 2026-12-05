#[cfg(windows)]
use windows::Win32::Graphics::Direct3D12::*;

pub(crate) const COMPUTE: u8 = 1;
pub(crate) const DRAWS: u8 = 2;
pub(crate) const SHADERS: u8 = COMPUTE | DRAWS;
const UNNAMED: u16 = 1 << 2;
const AFTER_COMPUTE: u16 = 1 << 3;
const AFTER_DRAWS: u16 = 1 << 4;
const NEEDS_MEMORY: u16 = 1 << 5;
const ALL_BITS: u16 = (SHADERS as u16) | UNNAMED | AFTER_COMPUTE | AFTER_DRAWS | NEEDS_MEMORY;

const GLOBAL: u32 = 0;
const TEXTURE: u32 = 1;
const BUFFER: u32 = 2;
const MOST: u32 = 4096;

#[repr(C)]
struct Group {
    kind: u32,
    count: u32,
    barriers: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Scope {
    sync_before: u32,
    sync_after: u32,
    access_before: u32,
    access_after: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Asked(u16);

impl Asked {
    pub(crate) const ALL: Asked =
        Asked((SHADERS as u16) | UNNAMED | AFTER_COMPUTE | AFTER_DRAWS | NEEDS_MEMORY);

    pub(crate) unsafe fn of(count: u32, groups: *const u8) -> Asked {
        if groups.is_null() || count > MOST {
            return Asked::ALL;
        }
        let mut asked = 0u16;
        for g in 0..count as usize {
            let group = unsafe { groups.cast::<Group>().add(g).read_unaligned() };
            let stride = match group.kind {
                GLOBAL => 16,
                TEXTURE => 64,
                BUFFER => 40,
                _ => return Asked::ALL,
            };
            if group.count > MOST || (group.count > 0 && group.barriers.is_null()) {
                return Asked::ALL;
            }
            for b in 0..group.count as usize {
                let scope = unsafe {
                    group
                        .barriers
                        .add(b * stride)
                        .cast::<Scope>()
                        .read_unaligned()
                };
                #[cfg(all(windows, feature = "diagnostics"))]
                seen(group.kind, scope);
                asked |= waited(group.kind, scope);
            }
        }
        Asked(asked)
    }

    pub(crate) fn word(self) -> u64 {
        u64::from(self.0)
    }

    pub(crate) fn from_word(word: u64) -> Asked {
        Asked((word as u16) & ALL_BITS)
    }

    pub(crate) fn stages(self) -> u8 {
        (self.0 as u8) & SHADERS
    }

    pub(crate) fn named(self) -> bool {
        self.0 & UNNAMED == 0
    }

    pub(crate) fn after_compute(self) -> bool {
        self.0 & AFTER_COMPUTE != 0
    }

    pub(crate) fn after_draws(self) -> bool {
        self.0 & AFTER_DRAWS != 0
    }

    pub(crate) fn after_all_shading(self) -> bool {
        self.0 & (AFTER_COMPUTE | AFTER_DRAWS) == (AFTER_COMPUTE | AFTER_DRAWS)
    }

    pub(crate) fn needs_memory(self) -> bool {
        self.0 & NEEDS_MEMORY != 0
    }
}

fn waited(kind: u32, scope: Scope) -> u16 {
    const NONE: u32 = 0;
    const NO_ACCESS: u32 = 0x8000_0000;
    const UNORDERED: u32 = 0x10;
    const DRAWING: u32 = 0x2 | 0x4 | 0x8 | 0x10 | 0x20 | 0x40;
    const COMPUTE_BIT: u32 = 0x80;
    const COMPUTING: u32 = COMPUTE_BIT | 0x800;
    const SHADING: u32 = 0x1000 | 0x2000;
    const READS: u32 = 0x1 | 0x2 | 0x4 | 0x40 | 0x80 | 0x200 | 0x800 | 0x2000 | 0x4000 | 0x1_0000;
    if scope.sync_before == NONE || scope.access_before == NO_ACCESS {
        return 0;
    }
    let reads = |access: u32| access != 0 && access & !READS == 0;
    if reads(scope.access_before) && (reads(scope.access_after) || scope.access_after == NO_ACCESS)
    {
        return 0;
    }
    if kind == TEXTURE {
        let unordered =
            |access: u32| access == 0 || (access != NO_ACCESS && access & UNORDERED != 0);
        if !unordered(scope.access_before) && !unordered(scope.access_after) {
            return 0;
        }
    }
    if scope.sync_before & !(DRAWING | COMPUTING | SHADING) != 0 {
        return Asked::ALL.0;
    }
    let mut bits = 0u16;
    if scope.sync_before & (COMPUTING | SHADING) != 0 {
        bits |= u16::from(COMPUTE);
    }
    if scope.sync_before & (DRAWING | SHADING) != 0 {
        bits |= u16::from(DRAWS);
    }
    // Pure WAR (read -> write) needs only an execution dependency (`VK_ACCESS_2_NONE`),
    // avoiding GPU L1/L2 cache writeback/invalidation.
    if !reads(scope.access_before) {
        bits |= NEEDS_MEMORY;
    }
    // Narrow SyncAfter only when explicitly compute-only; otherwise keep
    // ALL_SHADING (never emit EXECUTE_INDIRECT here, which triggers expensive
    // PFP_SYNC_ME stalls in vkd3d-proton, and never fall back to legacy UAV_BARRIER
    // on sync_after).
    if scope.sync_after == COMPUTE_BIT {
        bits |= AFTER_COMPUTE;
    } else if scope.sync_after != 0 && scope.sync_after & !DRAWING == 0 {
        bits |= AFTER_DRAWS;
    } else {
        bits |= AFTER_COMPUTE | AFTER_DRAWS;
    }
    bits
}

#[cfg(windows)]
pub(crate) fn precise() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let Some(host) = crate::host::host() else {
            return false;
        };
        let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
        let known = unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS12,
                (&raw mut options).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>() as u32,
            )
        };
        known.is_ok() && options.EnhancedBarriersSupported.as_bool()
    })
}

#[cfg(windows)]
pub(crate) fn after(stages: u8) -> D3D12_GLOBAL_BARRIER {
    let mut before = 0;
    if stages & COMPUTE != 0 {
        before |= D3D12_BARRIER_SYNC_COMPUTE_SHADING.0;
    }
    if stages & DRAWS != 0 {
        before |= D3D12_BARRIER_SYNC_VERTEX_SHADING.0 | D3D12_BARRIER_SYNC_PIXEL_SHADING.0;
    }
    D3D12_GLOBAL_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC(before),
        SyncAfter: D3D12_BARRIER_SYNC_ALL_SHADING,
        AccessBefore: D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
        AccessAfter: D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
    }
}

/// Builds a minimal D3D12 Enhanced Global Barrier for `stages_before` (already
/// narrowed to active/dirty stages on this command list) and the target scope
/// in `asked`: execution-only (`NO_ACCESS`) for pure WAR hazards, and scoped
/// `SyncAfter` (compute-only or draws-only when explicit).
#[cfg(windows)]
pub(crate) fn barrier(stages_before: u8, asked: Asked) -> D3D12_GLOBAL_BARRIER {
    let mut before = 0;
    if stages_before & COMPUTE != 0 {
        before |= D3D12_BARRIER_SYNC_COMPUTE_SHADING.0;
    }
    if stages_before & DRAWS != 0 {
        before |= D3D12_BARRIER_SYNC_VERTEX_SHADING.0 | D3D12_BARRIER_SYNC_PIXEL_SHADING.0;
    }
    let after = if asked.after_all_shading() {
        D3D12_BARRIER_SYNC_ALL_SHADING.0
    } else if asked.after_compute() {
        D3D12_BARRIER_SYNC_COMPUTE_SHADING.0
    } else if asked.after_draws() {
        D3D12_BARRIER_SYNC_VERTEX_SHADING.0 | D3D12_BARRIER_SYNC_PIXEL_SHADING.0
    } else {
        D3D12_BARRIER_SYNC_ALL_SHADING.0
    };
    let (access_before, access_after) = if !asked.needs_memory() {
        (
            D3D12_BARRIER_ACCESS_NO_ACCESS,
            D3D12_BARRIER_ACCESS_NO_ACCESS,
        )
    } else {
        (
            D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
            D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
        )
    };
    D3D12_GLOBAL_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC(before),
        SyncAfter: D3D12_BARRIER_SYNC(after),
        AccessBefore: access_before,
        AccessAfter: access_after,
    }
}

/// Builds a scoped Enhanced Global Barrier for `PipelineSyncX` / buffer waits:
/// flushes only the stages actually dirty on this command list (and `COPY` only
/// if a copy happened since the last flush) to `ALL_SHADING | COPY` with full
/// shader/scalar-constant/vertex/copy visibility (`UAV | SRV | CBV | VB |
/// COPY_SOURCE`) so RDNA3 vector (`V$`), scalar (`K$`), and L2 caches are all
/// coherent without triggering `EXECUTE_INDIRECT` (`PFP_SYNC_ME`) stalls.
#[cfg(windows)]
pub(crate) fn shader_sync(stages_before: u8, copy: bool) -> D3D12_GLOBAL_BARRIER {
    let mut before = 0;
    let mut access_before = 0;
    if stages_before & COMPUTE != 0 {
        before |= D3D12_BARRIER_SYNC_COMPUTE_SHADING.0;
        access_before |= D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0;
    }
    if stages_before & DRAWS != 0 {
        before |= D3D12_BARRIER_SYNC_VERTEX_SHADING.0 | D3D12_BARRIER_SYNC_PIXEL_SHADING.0;
        access_before |= D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0;
    }
    if copy {
        before |= D3D12_BARRIER_SYNC_COPY.0;
        access_before |= D3D12_BARRIER_ACCESS_COPY_DEST.0;
    }
    if before == 0 {
        before = D3D12_BARRIER_SYNC_COMPUTE_SHADING.0;
        access_before = D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0;
    }
    D3D12_GLOBAL_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC(before),
        SyncAfter: D3D12_BARRIER_SYNC(
            D3D12_BARRIER_SYNC_ALL_SHADING.0 | D3D12_BARRIER_SYNC_COPY.0,
        ),
        AccessBefore: D3D12_BARRIER_ACCESS(access_before),
        AccessAfter: D3D12_BARRIER_ACCESS(
            D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0
                | D3D12_BARRIER_ACCESS_SHADER_RESOURCE.0
                | D3D12_BARRIER_ACCESS_CONSTANT_BUFFER.0
                | D3D12_BARRIER_ACCESS_VERTEX_BUFFER.0
                | D3D12_BARRIER_ACCESS_COPY_SOURCE.0,
        ),
    }
}

/// Builds an Enhanced Global Barrier flushing BVH builder / raw-address compute
/// writes (and pending copies if `copy` is set) before hardware
/// `image_bvh64_intersect_ray` reads raw title memory — without stalling
/// graphics pipelines when the consumer is compute (`compute == true`).
#[cfg(windows)]
pub(crate) fn bvh_sync(compute: bool, copy: bool) -> D3D12_GLOBAL_BARRIER {
    let mut before = D3D12_BARRIER_SYNC_COMPUTE_SHADING.0;
    let mut access_before = D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0;
    if copy {
        before |= D3D12_BARRIER_SYNC_COPY.0;
        access_before |= D3D12_BARRIER_ACCESS_COPY_DEST.0;
    }
    let after = if compute {
        D3D12_BARRIER_SYNC_COMPUTE_SHADING
    } else {
        D3D12_BARRIER_SYNC_ALL_SHADING
    };
    D3D12_GLOBAL_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC(before),
        SyncAfter: after,
        AccessBefore: D3D12_BARRIER_ACCESS(access_before),
        AccessAfter: D3D12_BARRIER_ACCESS(
            D3D12_BARRIER_ACCESS_SHADER_RESOURCE.0
                | D3D12_BARRIER_ACCESS_UNORDERED_ACCESS.0
                | D3D12_BARRIER_ACCESS_CONSTANT_BUFFER.0,
        ),
    }
}

#[cfg(windows)]
pub(crate) const CLAMPED: D3D12_GLOBAL_BARRIER = D3D12_GLOBAL_BARRIER {
    SyncBefore: D3D12_BARRIER_SYNC_COMPUTE_SHADING,
    SyncAfter: D3D12_BARRIER_SYNC_EXECUTE_INDIRECT,
    AccessBefore: D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
    AccessAfter: D3D12_BARRIER_ACCESS_INDIRECT_ARGUMENT,
};

#[cfg(windows)]
pub(crate) unsafe fn record(list: &ID3D12GraphicsCommandList7, barrier: &D3D12_GLOBAL_BARRIER) {
    #[cfg(feature = "diagnostics")]
    let _sample = crate::host::rtstamps::sample(|| list, "port: named barrier");
    unsafe {
        list.Barrier(&[D3D12_BARRIER_GROUP {
            Type: D3D12_BARRIER_TYPE_GLOBAL,
            NumBarriers: 1,
            Anonymous: D3D12_BARRIER_GROUP_0 {
                pGlobalBarriers: barrier,
            },
        }]);
    }
}

#[cfg(all(windows, feature = "diagnostics"))]
#[derive(Clone, Copy)]
pub(crate) enum Count {
    Groups,
    GroupsNothing,
    GroupsCompute,
    GroupsDraws,
    GroupsUnnamed,
    Syncs,
    ClampsAfterWait,
    ClampsAsRecorded,
}

#[cfg(all(windows, feature = "diagnostics"))]
static COUNTS: [std::sync::atomic::AtomicU64; 8] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 8];

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) fn count(what: Count) {
    COUNTS[what as usize].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) fn count_groups(asked: Asked, precise: bool) {
    count(Count::Groups);
    count(match (precise && asked.named(), asked.stages()) {
        (false, _) => Count::GroupsUnnamed,
        (true, 0) => Count::GroupsNothing,
        (true, COMPUTE) => Count::GroupsCompute,
        (true, _) => Count::GroupsDraws,
    });
}

#[cfg(all(windows, feature = "diagnostics"))]
#[cfg(all(windows, feature = "diagnostics"))]
static SEEN: std::sync::Mutex<Option<std::collections::HashMap<(u32, Scope), u64>>> =
    std::sync::Mutex::new(None);

#[cfg(all(windows, feature = "diagnostics"))]
fn seen(kind: u32, scope: Scope) {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_default();
    if seen.len() < 256 || seen.contains_key(&(kind, scope)) {
        *seen.entry((kind, scope)).or_default() += 1;
    }
}

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) fn line(frames: f64) {
    let c = COUNTS
        .each_ref()
        .map(|c| c.swap(0, std::sync::atomic::Ordering::Relaxed) as f64 / frames);
    if c.iter().all(|&v| v == 0.0) {
        return;
    }
    tracing::info!(
        "waits per frame (precise {}): {:.0} barrier group calls of the title ({:.0} wait for nothing, {:.0} for compute, {:.0} for draws too, {:.0} for every shader), {:.0} pipeline syncs; clamp passes: {:.0} after a wait of their own, {:.0} as recorded",
        precise(),
        c[0],
        c[1],
        c[2],
        c[3],
        c[4],
        c[5],
        c[6],
        c[7]
    );
    let mut seen: Vec<_> = SEEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .unwrap_or_default()
        .into_iter()
        .collect();
    seen.sort_by_key(|&(shape, count)| {
        (
            std::cmp::Reverse(count),
            shape.0,
            shape.1.sync_before,
            shape.1.access_before,
        )
    });
    let top: Vec<String> = seen
        .iter()
        .take(24)
        .map(|((kind, s), count)| {
            format!(
                "{:.1}x {}{:#x}/{:#x}>{:#x}/{:#x}={}",
                *count as f64 / frames,
                ["global ", "texture ", "buffer "]
                    .get(*kind as usize)
                    .copied()
                    .unwrap_or("? "),
                s.sync_before,
                s.access_before,
                s.sync_after,
                s.access_after,
                waited(*kind, *s)
            )
        })
        .collect();
    tracing::info!(
        "the title's barriers per frame, sync/access before>after=stages waited for: {}",
        top.join("; ")
    );
}
