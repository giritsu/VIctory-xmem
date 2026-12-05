//! The title's level-of-detail and culling settings, overridden at load
//! (`VICTORY_LOD_SCALE`, `VICTORY_SMALL_CULL`, `VICTORY_VEHICLE_LOD_BIAS`;
//! each off without it): fewer and cheaper draws for the submitting thread.
//!
//! The title reads them from its own settings (`settings.xml` in its storage,
//! `advancedGraphics`: `lodScale`, `smallCullThreshold`, `vehicleLodBias`),
//! and the same values can be set there with no code at all
//! (with the title closed). These switches do it without touching the
//! title's files, for A/B runs and launch scripts: the places in
//! `CSettingsManager::ApplySettings` (+0x22434a0, game_scarlett_master.exe
//! 1.0.2.1, the function `crate::resolution` changes the output size in)
//! that copy each value from the live settings into the global the engine
//! reads are made to store the value asked for instead. Each place is
//! compared byte for byte first and left alone, said so, if it differs.
//!
//! The places and globals are ToLIManl/VIctory-Hydra's (ecbd78be7, "Stage
//! 14"); the code here is ours. What they did there (RTX 3060, Ryzen 5 5600X,
//! 1080p at 0.667 scale; self-reported, one PC, with other changes in the
//! same step): world draws 4,069 -> 2,674 a frame at 0.35 / 2.5 / 0.5, and
//! 2,369 with the preset of 0.25 / 3.5 / 1.5 and lower shadows; the median
//! 17.4 -> 21.7 fps. trustno1-coder/VIctory-NVIDIA#446 measured the
//! settings file route (RTX 3060, `lodScale` 1.0 -> 0.6 and `grassLod` 0.8
//! -> 0.4 with three effects off): 5,945 draws / 172 ms -> 4,212 / 125 ms at
//! one spot.
//!
//! The title does not leave the scale there: something stores 1.0 into it
//! later (its LOD start-up, +0x1df5040, does; seen once, some 40 s into a
//! run), while the distance made of it stays. So [`apply_asked`] also keeps
//! the globals at what was asked for the rest of the run ([`hold`]).
//!
//! What the picture loses: `lodScale` sets the distance to which the
//! detailed models are drawn, `clamp(lodScale, 0, 1) * 950 + 50` metres
//! (our settings file holds 1.0, 1,000 m; 0.35 is 382 m), so lower-detail
//! models and their pop come nearer. `smallCullThreshold` (1.0 as the title
//! ships) culls small objects sooner the higher it is. `vehicleLodBias`
//! (0.0) picks lower vehicle models the higher it is.

use crate::frame_rate::Patched;
use crate::resolution::Site;

/// The global the engine reads the world LOD scale from; written by
/// [`LOD_SCALE`], then turned into a distance (`clamp(s, 0, 1) * 950 + 50`
/// into +0x6b520b0) by the call that follows it (+0x5edebc0), from `xmm0`.
pub(crate) const LOD_SCALE_GLOBAL: usize = 0xa15e200;
/// The distance detailed models reach, in metres, made of it ([`LOD_SCALE`]).
pub(crate) const LOD_METRES_GLOBAL: usize = 0x6b520b0;
/// The small-object cull threshold's global ([`SMALL_CULL`]).
pub(crate) const SMALL_CULL_GLOBAL: usize = 0x684984c;
/// The vehicle LOD bias's global, stored by its setter +0x5eef340 (`vmovss
/// [+0x8fe0850], xmm0; ret`), which [`VEHICLE_LOD_BIAS`] calls.
pub(crate) const VEHICLE_LOD_BIAS_GLOBAL: usize = 0x8fe0850;
#[cfg(test)]
pub(crate) const VEHICLE_LOD_BIAS_SETTER: usize = 0x5eef340;

/// +0x224360a: `vmovss xmm0, [rsi+0xd4]` (the settings' `lodScale`) ;
/// `vmovss [+0xa15e200], xmm0`.
pub(crate) const LOD_SCALE: Site = Site {
    at: 0x224360a,
    what: "world LOD scale",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0xd4, 0x00, 0x00, 0x00, // vmovss xmm0, [rsi+0xd4]
        0xc5, 0xfa, 0x11, 0x05, 0xe6, 0xab, 0xf1, 0x07, // vmovss [rip+0x7f1abe6], xmm0
    ],
};

/// +0x2243651: `vmovss xmm0, [rsi+0x10c]` (`smallCullThreshold`) ;
/// `vmovss [+0x684984c], xmm0`.
pub(crate) const SMALL_CULL: Site = Site {
    at: 0x2243651,
    what: "small-object cull threshold",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0x0c, 0x01, 0x00, 0x00, // vmovss xmm0, [rsi+0x10c]
        0xc5, 0xfa, 0x11, 0x05, 0xeb, 0x61, 0x60, 0x04, // vmovss [rip+0x46061eb], xmm0
    ],
};

/// +0x2243720: `vmovss xmm0, [rsi+0x184]` (`vehicleLodBias`) ; `call
/// +0x5eef340`.
pub(crate) const VEHICLE_LOD_BIAS: Site = Site {
    at: 0x2243720,
    what: "vehicle LOD bias",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0x84, 0x01, 0x00, 0x00, // vmovss xmm0, [rsi+0x184]
        0xe8, 0x13, 0xbc, 0xca, 0x03, // call +0x5eef340
    ],
};

/// +0x1ce8bb0: `GetShadowMapResolution` tier-table lookup (`[1536, 1280, 2048, 4096]`).
pub(crate) const SHADOW_RES: Site = Site {
    at: 0x1ce8bb0,
    what: "shadow map resolution",
    bytes: &[
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0xbe, 0x00, 0x04, 0x00, 0x00, 0x83, 0xfa, 0x03,
        0x77, 0x0d, 0x89, 0xd0, 0x4c, 0x8d, 0x15, 0x2e, 0x64, 0x6f, 0x04, 0x41, 0x8b, 0x34, 0x82,
        0x48, 0x8b, 0x7c, 0x24, 0x60,
    ],
};

/// +0x5705b63: active shadow cascade count (`dword_1484DCE38 = 4`).
pub(crate) const SHADOW_CASCADE_COUNT: Site = Site {
    at: 0x5705b63,
    what: "shadow cascade count",
    bytes: &[0xc7, 0x05, 0xcb, 0x72, 0xdd, 0x02, 0x04, 0x00, 0x00, 0x00],
};

/// +0x5ad09fd: extended shadow distance (`[rsi+0x1c4]`, clamp to `[0, 1]` before `vmovss xmm2, [max]`).
pub(crate) const SHADOW_DIST_EXT: Site = Site {
    at: 0x5ad09fd,
    what: "extended shadow distance",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0xc4, 0x01, 0x00, 0x00, // vmovss xmm0, [rsi+0x1c4]
        0xc5, 0xfa, 0x10, 0x0d, 0xcb, 0x64, 0x4f, 0x00, // vmovss xmm1, [1.0f]
        0xc5, 0xe8, 0x57, 0xd2, // vxorps xmm2, xmm2, xmm2
        0xc5, 0xf2, 0x5d, 0xc8, // vminss xmm1, xmm1, xmm0
        0xc5, 0xfa, 0xc2, 0xc2, 0x01, // vcmpltss xmm0, xmm0, xmm2
    ],
};

/// +0x5ad0b50: 4-cascade shadow distance setter entry (clamp `xmm0` to `[0, 1]` before `vmovss xmm2, [max]`).
pub(crate) const SHADOW_DIST_CASCADES: Site = Site {
    at: 0x5ad0b50,
    what: "4-cascade shadow distance",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x0d, 0x80, 0x63, 0x4f, 0x00, // vmovss xmm1, [1.0f]
        0xc5, 0xe8, 0x57, 0xd2, // vxorps xmm2, xmm2, xmm2
        0xc5, 0xf2, 0x5d, 0xc8, // vminss xmm1, xmm1, xmm0
        0xc5, 0xfa, 0xc2, 0xc2, 0x01, // vcmpltss xmm0, xmm0, xmm2
    ],
};

/// +0x2243645: `maxTexUpgradesPerFrame` (`[rsi+0x110]`) -> `[0x146849848]`.
pub(crate) const MAX_TEX_UPGRADES: Site = Site {
    at: 0x2243645,
    what: "max texture upgrades per frame",
    bytes: &[
        0x8b, 0x86, 0x10, 0x01, 0x00, 0x00, // mov eax, [rsi+0x110]
        0x89, 0x05, 0xf7, 0x61, 0x60, 0x04, // mov [rip+0x46061f7], eax
    ],
};

/// +0x22436f4: `shadowGrassShadows` (`[rsi+0x154]`) -> `+0x58cb810`.
pub(crate) const SHADOW_GRASS_CALL: Site = Site {
    at: 0x22436f4,
    what: "grass shadows quality",
    bytes: &[
        0x8b, 0x8e, 0x54, 0x01, 0x00, 0x00, 0xe8, 0x11, 0x81, 0x68, 0x03,
    ],
};

/// +0x5ad0a73: `shadowAlphaTintedShadows` & `shadowParticleShadows`.
pub(crate) const SHADOW_ALPHA_PARTICLE: Site = Site {
    at: 0x5ad0a73,
    what: "alpha-tinted & particle shadows",
    bytes: &[
        0x8a, 0x8e, 0x50, 0x01, 0x00, 0x00, 0xe8, 0xf2, 0x4e, 0x53, 0xfa, 0x88, 0x05, 0xa1, 0xc3,
        0xa0, 0x02, 0x45, 0x31, 0xc9, 0x8a, 0x86, 0x59, 0x01, 0x00, 0x00, 0x88, 0x05, 0xa1, 0xc3,
        0xa0, 0x02,
    ],
};

/// +0x1c9bea0: volumetric/reflection map resolution setter (128px / 7 mips when `setg al` NOP'd).
pub(crate) const VOLUMETRIC_RES: Site = Site {
    at: 0x1c9bea0,
    what: "volumetric/reflection map resolution",
    bytes: &[
        0x31, 0xc0, 0x85, 0xc9, 0xb9, 0x80, 0x00, 0x00, 0x00, 0xc6, 0x05, 0xc4, 0x8b, 0x8b, 0x06,
        0x01, 0x0f, 0x9f, 0xc0, 0xc4, 0xe2, 0x79, 0xf7, 0xc9, 0x89, 0x05, 0x82, 0x57, 0x8b, 0x06,
        0x83, 0xc0, 0x07, 0x89, 0x0d, 0x61, 0x57, 0x8b, 0x06, 0x89, 0x05, 0x5f, 0x57, 0x8b, 0x06,
        0xc3,
    ],
};

/// +0x22436c7: `volumetricsRaymarchQuality` (`[rsi+0x194]`).
pub(crate) const VOL_RAYMARCH_CALL: Site = Site {
    at: 0x22436c7,
    what: "volumetrics raymarch quality",
    bytes: &[
        0x8b, 0x8e, 0x94, 0x01, 0x00, 0x00, 0xc5, 0xf8, 0x77, 0xe8, 0xcb, 0x44, 0xc9, 0x03,
    ],
};

/// +0x22436d5: `volumetricsLightingQuality` (`[rsi+0x190]`).
pub(crate) const VOL_LIGHT_CALL: Site = Site {
    at: 0x22436d5,
    what: "volumetrics lighting quality",
    bytes: &[
        0x8b, 0x8e, 0x90, 0x01, 0x00, 0x00, 0xe8, 0xd0, 0x44, 0xc9, 0x03,
    ],
};

/// +0x22436e9: `treeTessellationEnabled` (`[rsi+0x17c]`).
pub(crate) const TREE_TESS_CALL: Site = Site {
    at: 0x22436e9,
    what: "tree tessellation",
    bytes: &[
        0x8a, 0x8e, 0x7c, 0x01, 0x00, 0x00, 0xe8, 0x8c, 0x82, 0xc7, 0x03,
    ],
};

/// +0x22436ff: `treeQuality` primary (`[rsi+0x178]`).
pub(crate) const TREE_QUAL_1_CALL: Site = Site {
    at: 0x22436ff,
    what: "tree quality (primary)",
    bytes: &[
        0x8b, 0x8e, 0x78, 0x01, 0x00, 0x00, 0xe8, 0x66, 0x41, 0xc7, 0x03,
    ],
};

/// +0x2243715: `treeQuality` secondary (`[rsi+0x178]`).
pub(crate) const TREE_QUAL_2_CALL: Site = Site {
    at: 0x2243715,
    what: "tree quality (secondary)",
    bytes: &[
        0x8b, 0x8e, 0x78, 0x01, 0x00, 0x00, 0xe8, 0x70, 0x82, 0xc7, 0x03,
    ],
};

/// +0x224370a: foliage distance tier (`[rsi+0x180]`).
pub(crate) const FOLIAGE_LOD_TIER: Site = Site {
    at: 0x224370a,
    what: "foliage distance tier",
    bytes: &[
        0x8b, 0x8e, 0x80, 0x01, 0x00, 0x00, 0xe8, 0xbb, 0x41, 0xc7, 0x03,
    ],
};

/// +0x2243738: `tessellation` & `deepsurfaceQuality` (`[rsi+0x80]`, `[rsi+0xb8]`).
pub(crate) const TESS_DEEPSURF_CALL: Site = Site {
    at: 0x2243738,
    what: "tessellation & deepsurface quality",
    bytes: &[
        0x8b, 0x8e, 0x80, 0x00, 0x00, 0x00, 0x8b, 0x96, 0xb8, 0x00, 0x00, 0x00, 0xe8, 0xb7, 0x42,
        0x3c, 0x00,
    ],
};

/// +0x2243767: subsystem iteration-count tier (`[rsi+0x60]`, `[rsi+0xd0]`) -> `+0x59d8fc0`.
pub(crate) const SUBSYSTEM_ITER_TIER: Site = Site {
    at: 0x2243767,
    what: "subsystem iteration-count tier",
    bytes: &[
        0x8b, 0x4e, 0x60, 0x8b, 0x96, 0xd0, 0x00, 0x00, 0x00, 0xe8, 0x4b, 0x58, 0x79, 0x03,
    ],
};

const WORLD_LOD_TABLE_RVA: usize = 0x7453e24;

/// +0x4fd06cb: squared `texLodScale_Mat_High/Med/Low` (`+0x7453e24/+0x7453e28/+0x7453e2c`)
/// texture-streaming distance multipliers.
pub(crate) const WORLD_LOD_DIST_SCALE: Site = Site {
    at: 0x4fd06cb,
    what: "world LOD distance scale",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x0d, 0x51, 0x37, 0x48, 0x02, 0x48, 0x8b, 0x07, 0xc5, 0xf2, 0x59, 0xc9,
        0xc5, 0xf2, 0x59, 0xc8, 0xc5, 0xfa, 0x11, 0x08, 0xc5, 0xfa, 0x10, 0x0d, 0x3e, 0x37, 0x48,
        0x02, 0xc5, 0xf2, 0x59, 0xc9, 0xc5, 0xf2, 0x59, 0xc8, 0xc5, 0xfa, 0x11, 0x48, 0x04, 0xc5,
        0xfa, 0x10, 0x0d, 0x2d, 0x37, 0x48, 0x02, 0xc5, 0xf2, 0x59, 0xc9, 0xc5, 0xf2, 0x59, 0xc0,
        0xc5, 0xfa, 0x11, 0x40, 0x08,
    ],
};

/// +0x22aee6: `call +0x229b60; mov BYTE PTR [+0x876e1c0], al` (`g_SR_Active`).
/// Patching the `call` to `xor eax, eax; nop; nop; nop` forces `g_SR_Active = 0`
/// every frame while leaving `g_SR_Enabled` (`+0x876e10c`) = `1`, so
/// `StochReflect_Init` allocates `g_SR_Targets` (`+0x876e3a0`) normally (no
/// NULL deref at `+0x7feab0`), ALL 15 Stochastic Reflection passes + per-frame
/// CPU update early-return cleanly, AND the lighting combiner (`+0x50cde10`)
/// sees `g_SR_Active == 0` and falls back to SSR/cubemaps without reading
/// uninitialized SR targets.
pub(crate) const STOCH_REFLECT_ACTIVE: Site = Site {
    at: 0x22aee6,
    what: "stochastic reflections active flag",
    bytes: &[
        0xe8, 0x75, 0xec, 0xff, 0xff, // call +0x229b60
        0x88, 0x05, 0xcf, 0x32, 0x54, 0x08, // mov BYTE PTR [+0x876e1c0], al
    ],
};

/// +0x6b4dd80 (`.data`): native RAGE 9 RTGI Primary world-cache per-frame
/// probe budgets (`[gather_budget=256, shade_budget=256]`, read at `+0x358a94a`
/// / `+0x358a960` and passed as root constants to `CS_Primary_Schedule`).
pub(crate) const RTGI_PRIMARY_BUDGET: Site = Site {
    at: 0x6b4dd80,
    what: "RTGI Primary probe budget",
    bytes: &[0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00],
};

/// +0x6b4de0c (`.data`): native RAGE 9 RTGI IrradianceCache world-cache
/// per-frame probe budgets (`[gather_budget=256, shade_budget=256]`, read at
/// `+0x3577032` / `+0x3577048` and passed as root constants to
/// `CS_IrradianceCache_Schedule`).
pub(crate) const RTGI_IRRADIANCE_BUDGET: Site = Site {
    at: 0x6b4de0c,
    what: "RTGI IrradianceCache probe budget",
    bytes: &[0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00],
};

/// +0x6b4e030 (`.data`): Stochastic Reflections quality tier read by
/// `SR_Helper_52d22f0` (`DWORD [+0x6b4e030]`, default `4`, initialized from
/// `[GetRtQualityPreset(tier) + 0x38]` at `+0x1eed73e`).
pub(crate) const STOCH_REFLECT_QUALITY: Site = Site {
    at: 0x6b4e030,
    what: "stochastic reflections quality tier",
    bytes: &[0x04, 0x00, 0x00, 0x00],
};

/// Master 4-tier RT quality table (`+0x6b4d760`, 4 × `0x100` bytes, returned by
/// `GetRtQualityPreset` at `+0x5451e10`). Tier 1 (`+0x6b4d860`) and Tier 2
/// (`+0x6b4d960`) keep full RTGI + RT Reflections + RT Shadows + every native
/// denoiser enabled (`+0xbc..+0xd8`), while allowing native per-subsystem
/// tuning using Rockstar's own Tier-0 (`+0x6b4d760`) ray/cache budgets.
///
/// `+0x04`: ScreenProbes ray grid dimension (`4` -> 4×4 = 16 rays/probe in
/// T1/T2; `2` -> 2×2 = 4 rays/probe in Rockstar's Tier 0, read by
/// `ScreenProbes_Init` at `+0x1ee7ff9` and stored to `+0x6b4dce0`).
pub(crate) const RT_SP_RAYS_T1: Site = Site {
    at: 0x6b4d864,
    what: "RT ScreenProbes ray dim (tier 1)",
    bytes: &[0x04, 0x00, 0x00, 0x00],
};
pub(crate) const RT_SP_RAYS_T2: Site = Site {
    at: 0x6b4d964,
    what: "RT ScreenProbes ray dim (tier 2)",
    bytes: &[0x04, 0x00, 0x00, 0x00],
};

/// `+0x10`: ScreenProbes secondary history/specular target flag (`0x0101` in
/// T1/T2/T3 vs `0x0100` in Rockstar's Tier 0 at `+0x6b4d770`, read by
/// `ScreenProbes_Init` at `+0x1ee80c4` / `+0x1ee8dc5`). Clearing byte `+0x10`
/// to `0` skips allocating the ping-pong secondary ScreenProbe targets
/// (`+0x876a290`/`+0x876a2a0`), which runtime passes (`+0x3566d1d`,
/// `+0x35703c1`, `+0x3570421`) natively NULL-check and zero weight
/// `[+0x6b4dbd0]`.
pub(crate) const RT_SP_SEC_T1: Site = Site {
    at: 0x6b4d870,
    what: "RT ScreenProbes secondary target flag (tier 1)",
    bytes: &[0x01, 0x01, 0x00, 0x00],
};
pub(crate) const RT_SP_SEC_T2: Site = Site {
    at: 0x6b4d970,
    what: "RT ScreenProbes secondary target flag (tier 2)",
    bytes: &[0x01, 0x01, 0x00, 0x00],
};

/// `+0x20..+0x2b`: Stochastic Reflections per-layer resolution divider shifts
/// (`[1, 1, 1]` = half-res `/2` in T0/T1/T2, `[0, 0, 0]` = full-res `/1` in
/// T3; read dynamically via `shlx div, 1, shift` in `StochReflect_Init` at
/// `+0x1eeaa56..+0x1eeab69`, and all runtime dispatch dimensions at
/// `+0x358e208..+0x358f1b6` read the created texture dimensions directly).
pub(crate) const RT_SR_RES_SHIFT_T1: Site = Site {
    at: 0x6b4d880,
    what: "RT StochReflect layer res shifts (tier 1)",
    bytes: &[
        0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
    ],
};
pub(crate) const RT_SR_RES_SHIFT_T2: Site = Site {
    at: 0x6b4d980,
    what: "RT StochReflect layer res shifts (tier 2)",
    bytes: &[
        0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
    ],
};

/// `+0x38`: Stochastic Reflections quality tier (`4` in T0/T1/T2, `16` in T3;
/// copied into `+0x6b4e030` by `StochReflect_Init` at `+0x1eed73e`).
pub(crate) const RT_SR_QUALITY_T1: Site = Site {
    at: 0x6b4d898,
    what: "RT StochReflect quality (tier 1)",
    bytes: &[0x04, 0x00, 0x00, 0x00],
};
pub(crate) const RT_SR_QUALITY_T2: Site = Site {
    at: 0x6b4d998,
    what: "RT StochReflect quality (tier 2)",
    bytes: &[0x04, 0x00, 0x00, 0x00],
};

/// `+0x40`: Stochastic Reflections trace step budget (`24` in T1/T2, `12` in
/// Rockstar's Tier 0, `32` in T3; copied to `+0x876e124` at `+0x1eed738`).
pub(crate) const RT_SR_STEPS_T1: Site = Site {
    at: 0x6b4d8a0,
    what: "RT StochReflect steps (tier 1)",
    bytes: &[0x18, 0x00, 0x00, 0x00],
};
pub(crate) const RT_SR_STEPS_T2: Site = Site {
    at: 0x6b4d9a0,
    what: "RT StochReflect steps (tier 2)",
    bytes: &[0x18, 0x00, 0x00, 0x00],
};

/// `+0xdc..+0xe4`: Stochastic Reflections per-layer trace distances
/// (`[50.0f, 50.0f, 50.0f]` in T1/T2/T3; packed as fp16 into shader CB at
/// `+0x358f0f0` / `+0x358f154`).
pub(crate) const RT_SR_DIST_T1: Site = Site {
    at: 0x6b4d93c,
    what: "RT StochReflect preset distance (tier 1)",
    bytes: &[
        0x00, 0x00, 0x48, 0x42, 0x00, 0x00, 0x48, 0x42, 0x00, 0x00, 0x48, 0x42,
    ],
};
pub(crate) const RT_SR_DIST_T2: Site = Site {
    at: 0x6b4da3c,
    what: "RT StochReflect preset distance (tier 2)",
    bytes: &[
        0x00, 0x00, 0x48, 0x42, 0x00, 0x00, 0x48, 0x42, 0x00, 0x00, 0x48, 0x42,
    ],
};

/// `+0x6b4e010` (`.data`): Stochastic Reflections runtime max trace distances
/// (`[75.0f, 150.0f, 75.0f, 75.0f]`).
pub(crate) const RT_SR_MAX_DIST: Site = Site {
    at: 0x6b4e010,
    what: "RT StochReflect max trace distance",
    bytes: &[
        0x00, 0x00, 0x96, 0x42, 0x00, 0x00, 0x16, 0x43, 0x00, 0x00, 0x96, 0x42, 0x00, 0x00, 0x96,
        0x42,
    ],
};

/// `+0xf8`: RTGI WorldCache size tier (`5` -> `4096` Primary / `32768`
/// IrradianceCache probes in T1/T2/T3; `3` -> `3072` / `24576` probes in
/// Rockstar's Tier 0, read by `RTGI_WorldCache_Init` at `+0xcd3b7e`).
pub(crate) const RT_WC_TIER_T1: Site = Site {
    at: 0x6b4d958,
    what: "RTGI WorldCache size tier (tier 1)",
    bytes: &[0x05, 0x00, 0x00, 0x00],
};
pub(crate) const RT_WC_TIER_T2: Site = Site {
    at: 0x6b4da58,
    what: "RTGI WorldCache size tier (tier 2)",
    bytes: &[0x05, 0x00, 0x00, 0x00],
};

/// `+0x50..+0xb0` (96 bytes): Rockstar's Tier-0 (`+0x6b4d7b0`) Stochastic
/// Reflections roughness cutoff ramps copied by `StochReflect_Init`
/// (`+0x1eed69f..+0x1eed702`) into `+0x6b4df60/+0x6b4df70/+0x6b4df80/+0x6b4df90`
/// and `+0x876e160/+0x876e170/+0x876e180`:
/// - `+0x50`: `[0.2, 0.3, 0.2, 0.2]` (vs `[0.3, 0.4, 0.3, 0.3]` in T1/T2)
/// - `+0x60`: `[0.5, 1.0, 0.5, 0.5]`
/// - `+0x70`: `[0.25, 0.75, 0.25, 0.25]`
/// - `+0x80/+0x90/+0xa0`: `[0.5, 1.0, 0.5, 0.5]` × 3 (vs `[0.75, 1.0, 0.75, 0.75]` in T1).
pub(crate) const RT_SR_ROUGHNESS_T0_BYTES: [u8; 96] = [
    0xcd, 0xcc, 0x4c, 0x3e, 0x9a, 0x99, 0x99, 0x3e, 0xcd, 0xcc, 0x4c, 0x3e, 0xcd, 0xcc, 0x4c, 0x3e,
    0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x00, 0x3f,
    0x00, 0x00, 0x80, 0x3e, 0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x80, 0x3e, 0x00, 0x00, 0x80, 0x3e,
    0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x00, 0x3f,
    0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x00, 0x3f,
    0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x00, 0x3f,
];
pub(crate) const RT_SR_ROUGHNESS_T1: Site = Site {
    at: 0x6b4d8b0,
    what: "RT StochReflect roughness cutoffs (tier 1)",
    bytes: &[
        0x9a, 0x99, 0x99, 0x3e, 0xcd, 0xcc, 0xcc, 0x3e, 0x9a, 0x99, 0x99, 0x3e, 0x9a, 0x99, 0x99,
        0x3e, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00,
        0x00, 0x3f, 0x00, 0x00, 0x80, 0x3e, 0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x80, 0x3e, 0x00,
        0x00, 0x80, 0x3e, 0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x40, 0x3f,
        0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x40,
        0x3f, 0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00,
        0x40, 0x3f, 0x00, 0x00, 0x40, 0x3f,
    ],
};
pub(crate) const RT_SR_ROUGHNESS_T2: Site = Site {
    at: 0x6b4d9b0,
    what: "RT StochReflect roughness cutoffs (tier 2)",
    bytes: &[
        0x9a, 0x99, 0x99, 0x3e, 0xcd, 0xcc, 0xcc, 0x3e, 0x9a, 0x99, 0x99, 0x3e, 0x9a, 0x99, 0x99,
        0x3e, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00,
        0x80, 0x3f, 0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x40, 0x3f, 0x00, 0x00, 0x00, 0x3f, 0x00,
        0x00, 0x00, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3e, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3e, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3e, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ],
};

/// +0x7579a: `Set64BitMortonCodes(true)` call site 1 (`mov dl, 1; call [IAT+0x6793fa8]`).
pub(crate) const BVH_MORTON_1: Site = Site {
    at: 0x7579a,
    what: "BVH 32-bit Morton codes (site 1)",
    bytes: &[0xb2, 0x01, 0xff, 0x15, 0x06, 0xe8, 0x71, 0x06],
};

/// +0x2490499: `Set64BitMortonCodes(true)` call site 2 (`grcGraphicsContext`,
/// `mov dl, 1; call [IAT+0x6793fa8]`).
pub(crate) const BVH_MORTON_2: Site = Site {
    at: 0x2490499,
    what: "BVH 32-bit Morton codes (site 2)",
    bytes: &[0xb2, 0x01, 0xff, 0x15, 0x07, 0x3b, 0x30, 0x04],
};

/// +0xfe51d9: `Set64BitMortonCodes(true)` call site 3 (`grcComputeContext`
/// async compute BVH builder, `mov dl, 1; call [IAT+0x6793fa8]`).
pub(crate) const BVH_MORTON_3: Site = Site {
    at: 0xfe51d9,
    what: "BVH 32-bit Morton codes (site 3, async compute)",
    bytes: &[0xb2, 0x01, 0xff, 0x15, 0xc7, 0xed, 0x7a, 0x05],
};

/// +0x56ac114: `Set64BitMortonCodes(true)` call site 4 (`GetRaytracingAccelerationStructurePrebuildInfo`
/// wrapper, `mov dl, 1; mov rsi, r8; call [IAT+0x6793fa8]`).
pub(crate) const BVH_MORTON_4: Site = Site {
    at: 0x56ac114,
    what: "BVH 32-bit Morton codes (site 4, prebuild)",
    bytes: &[
        0xb2, 0x01, 0x4c, 0x89, 0xc6, 0xff, 0x15, 0x89, 0x7e, 0x0e, 0x01,
    ],
};

/// +0x325e744: `BVH_Tier_Config` tier dispatch (`cmp ecx, 3; je +0x3e; test ecx, ecx; jne +0x7c`).
/// NOPing these 9 bytes falls straight through into Rockstar's native Tier-0 branch
/// (`+0x325e74d`): `1 MB` dynamic skinning budget (`+0x84207dc`, vs `3 MB` on Series S),
/// `0x90000`/`0xc0000` per-frame build budgets (`+0x84207e8/+0x84207ec`, -25%), and
/// `0x1e000` secondary budgets (`+0x840d920/+0x840d924`, -25%), keeping the exact same
/// `250 MB` BVH memory pool (`+0x84207e0`) and `6,144` TLAS limit (`+0x84207d8`).
pub(crate) const BVH_TIER_CONFIG: Site = Site {
    at: 0x325e744,
    what: "BVH native tier-0 per-frame budgets",
    bytes: &[0x83, 0xf9, 0x03, 0x74, 0x3e, 0x85, 0xc9, 0x75, 0x7c],
};

/// Dynamic skinned BVH entity cap/frame (`0x180` = 384 on Series S, checked against
/// `+0x840dc50` / `+0x840d8ec`). Overflowing entities gracefully fall back to their
/// static/unskinned BLAS (verified at `+0x6a8e79..+0x6a8eab`).
pub(crate) const BVH_DYN_CAP_1: Site = Site {
    at: 0x751ea,
    what: "BVH dynamic skinned entity cap (site 1)",
    bytes: &[0x41, 0xb8, 0x80, 0x01, 0x00, 0x00],
};
pub(crate) const BVH_DYN_CAP_2: Site = Site {
    at: 0x6a8e9a,
    what: "BVH dynamic skinned entity cap (site 2)",
    bytes: &[0xb9, 0x80, 0x01, 0x00, 0x00],
};
pub(crate) const BVH_DYN_CAP_3: Site = Site {
    at: 0x515fa78,
    what: "BVH dynamic skinned entity cap (site 3)",
    bytes: &[0xb8, 0x80, 0x01, 0x00, 0x00],
};

/// +0x5700a0f: `mov DWORD PTR [rax+0x188], 4` inside `ApplySettings` for `g_ShadowMgr`
/// (`QWORD [+0xab7f990]`). Rockstar hardcodes tier `4` (MAX) whenever RT shadows are enabled,
/// overriding `g_ShadowMgr::GetTier()` (`+0x3281e50`) which uses dynamic `[+0x180]` (`1` vs `4`
/// from `+0x10735d0`) when `[+0x188] == 5` (Auto) or fixed tiers `0..3`.
pub(crate) const RT_SHADOW_TIER: Site = Site {
    at: 0x5700a0f,
    what: "RT shadows native quality tier",
    bytes: &[0xc7, 0x80, 0x88, 0x01, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00],
};

/// +0xf67414: `vmovss xmm0, DWORD PTR [rax+0x128]; vmovss DWORD PTR [rsp+0x19c], xmm0`
/// copying `g_CascadeShadowClassify + 0x128` (default `0.002f` from shared `.rdata+0x615d128`)
/// into the `CS_ShadowTileBalanceRTCost` constant buffer. Replaced in-place with
/// `mov DWORD PTR [rsp+0x19c], imm32` + 6 NOPs without touching `rax` or shared `.rdata`.
pub(crate) const RT_SHADOW_COST: Site = Site {
    at: 0xf67414,
    what: "RT shadow tile balance cost threshold",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x80, 0x28, 0x01, 0x00, 0x00, 0xc5, 0xfa, 0x11, 0x84, 0x24, 0x9c, 0x01,
        0x00, 0x00,
    ],
};

/// +0x61e0748 (`.rdata`): BVH build flags lookup table
/// (`[0x8=PREFER_FAST_BUILD, 0x0=NONE, 0x4=PREFER_FAST_TRACE]`).
pub(crate) const BVH_FLAGS_TABLE: Site = Site {
    at: 0x61e0748,
    what: "BVH build flags table",
    bytes: &[
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
    ],
};

/// Base of Rockstar's 32-float per-category `g_LodScale` platform table
/// (`+0xa15e080..+0xa15e0ff`), populated once at boot by
/// `g_LodScale_Init_Platform` (`+0x5efeee0`, called at `+0x1df508e`) and read
/// every frame by `CSceneLodScale::Update` (`+0x3e57540..+0x3e57a7c`).
pub(crate) const G_LOD_SCALE_BASE: usize = 0xa15e080;

/// Minimum allowed float when scaling `g_LodScale` categories so even
/// Rockstar's lowest Series S slot (`0.3` at slot 18) stays safely visible.
pub(crate) const G_LOD_SCALE_MIN: f32 = 0.15;

/// The 22 slots in `g_LodScale` (`+0xa15e080 + slot*4`) that
/// `CSceneLodScale::Update` (`+0x3e57a27..+0x3e57a74`) copies straight into
/// the active table (`+0xa15e100..+0xa15e17f`) WITHOUT multiplying by
/// `VICTORY_LOD_SCALE` (`+0xa15e200` / `xmm10`). Slots `0` and `11..=17`
/// already scale with `VICTORY_LOD_SCALE`, and slots `1` and `10` are
/// dynamic camera/FOV factors, so they are left untouched.
pub(crate) const G_LOD_SCALE_NON_GLOBAL_SLOTS: [usize; 22] = [
    2, 3, 4, 5, 6, 7, 8, 9, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
];

/// +0x1df508c: `mov ecx, eax; call +0x5efeee0` (`g_LodScale_Init_Platform`).
/// Verified read-only before scaling `+0xa15e080..+0xa15e0ff` so another
/// title build is never touched.
pub(crate) const G_LOD_SCALE_INIT_CALL: Site = Site {
    at: 0x1df508c,
    what: "category LOD scale table init",
    bytes: &[0x89, 0xc1, 0xe8, 0x4d, 0x9e, 0x10, 0x04],
};

/// Secondary visibility scan passes (`Pass2..Pass6`, storing to
/// `0x7129090..0x71290b0`, distinct from Main Camera `Pass1` at `+0x1da513` ->
/// `0x99fecd8`). Each reads `SMALL_CULL_GLOBAL` (`+0x684984c`) into `xmm0` and
/// stores it at `[rdi/rsi+0x20]` (13 bytes). Replaced in-place with
/// `mov DWORD PTR [rdi/rsi+0x20], imm32` + 6 NOPs for `VICTORY_SECONDARY_SMALL_CULL`
/// so shadow/reflection/secondary views cull sub-pixel clutter aggressively
/// while keeping the Main Camera sharp.
pub(crate) const SECONDARY_SMALL_CULL_1: Site = Site {
    at: 0x1da692,
    what: "secondary pass 2 small-object cull",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x05, 0xb2, 0xf1, 0x66, 0x06, 0xc5, 0xfa, 0x11, 0x47, 0x20,
    ],
};
pub(crate) const SECONDARY_SMALL_CULL_2: Site = Site {
    at: 0x1da9f2,
    what: "secondary pass 3 small-object cull",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x05, 0x52, 0xee, 0x66, 0x06, 0xc5, 0xfa, 0x11, 0x47, 0x20,
    ],
};
pub(crate) const SECONDARY_SMALL_CULL_3: Site = Site {
    at: 0x1dae03,
    what: "secondary pass 4 small-object cull",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x05, 0x41, 0xea, 0x66, 0x06, 0xc5, 0xfa, 0x11, 0x46, 0x20,
    ],
};
pub(crate) const SECONDARY_SMALL_CULL_4: Site = Site {
    at: 0x1dafb5,
    what: "secondary pass 5 small-object cull",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x05, 0x8f, 0xe8, 0x66, 0x06, 0xc5, 0xfa, 0x11, 0x46, 0x20,
    ],
};
pub(crate) const SECONDARY_SMALL_CULL_5: Site = Site {
    at: 0x1db31d,
    what: "secondary pass 6 small-object cull",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x05, 0x27, 0xe5, 0x66, 0x06, 0xc5, 0xfa, 0x11, 0x46, 0x20,
    ],
};

/// `rel32` from the end of an instruction at image offset `next` to `to`.
fn rel(to: usize, next: usize) -> [u8; 4] {
    ((to as i64 - next as i64) as i32).to_le_bytes()
}

/// What goes at [`LOD_SCALE`] (16 bytes): `mov eax, scale ; mov
/// [+0xa15e200], eax ; vmovd xmm0, eax ; nop`, so the call after it is
/// handed the same value in `xmm0`.
pub(crate) fn lod_scale_code(scale: f32) -> Vec<u8> {
    let mut c = vec![0xb8];
    c.extend(scale.to_bits().to_le_bytes());
    c.extend([0x89, 0x05]);
    c.extend(rel(LOD_SCALE_GLOBAL, LOD_SCALE.at + c.len() + 4));
    c.extend([0xc5, 0xf9, 0x6e, 0xc0, 0x90]);
    c
}

/// `mov dword [rip+d], value` storing to `global` from an instruction at
/// `at`, padded with `nop` to `len` bytes.
fn store_code(at: usize, global: usize, value: f32, len: usize) -> Vec<u8> {
    let mut c = vec![0xc7, 0x05];
    // (The displacement counts from the end of the instruction, past its
    // four bytes of value.)
    c.extend(rel(global, at + c.len() + 8));
    c.extend(value.to_bits().to_le_bytes());
    c.resize(len, 0x90);
    c
}

/// What goes at [`SMALL_CULL`] (16 bytes): the threshold stored to its
/// global.
pub(crate) fn small_cull_code(threshold: f32) -> Vec<u8> {
    store_code(
        SMALL_CULL.at,
        SMALL_CULL_GLOBAL,
        threshold,
        SMALL_CULL.bytes.len(),
    )
}

/// Replaces `vmovss xmm0, [rip+SMALL_CULL_GLOBAL]; vmovss [rdi/rsi+0x20], xmm0`
/// (13 bytes) with `mov DWORD PTR [rdi/rsi+0x20], threshold_bits` (7 bytes) + 6 NOPs.
pub(crate) fn secondary_small_cull_code(site: &Site, threshold: f32) -> Vec<u8> {
    let modrm = site.bytes[11]; // 0x47 = [rdi+disp8], 0x46 = [rsi+disp8]
    let disp8 = site.bytes[12]; // 0x20
    let mut c = Vec::with_capacity(site.bytes.len());
    c.extend_from_slice(&[0xc7, modrm, disp8]);
    c.extend_from_slice(&threshold.to_bits().to_le_bytes());
    c.resize(site.bytes.len(), 0x90);
    c
}

/// What goes at [`VEHICLE_LOD_BIAS`] (13 bytes): the bias stored to the
/// global its setter writes, the setter not called.
pub(crate) fn vehicle_lod_bias_code(bias: f32) -> Vec<u8> {
    store_code(
        VEHICLE_LOD_BIAS.at,
        VEHICLE_LOD_BIAS_GLOBAL,
        bias,
        VEHICLE_LOD_BIAS.bytes.len(),
    )
}

/// What goes at [`STOCH_REFLECT_ACTIVE`] to force `g_SR_Active` (`+0x876e1c0`) = 0
/// cleanly every frame (`xor eax, eax; nop; nop; nop; mov [+0x876e1c0], al`).
pub(crate) fn stoch_reflect_off_code() -> Vec<u8> {
    let mut c = STOCH_REFLECT_ACTIVE.bytes.to_vec();
    c[..5].copy_from_slice(&[0x31, 0xc0, 0x90, 0x90, 0x90]);
    c
}

/// What goes at [`RTGI_PRIMARY_BUDGET`] / [`RTGI_IRRADIANCE_BUDGET`] to set
/// both per-frame gather and shade probe budgets to `budget` (default `256`).
pub(crate) fn rtgi_budget_code(budget: u32) -> Vec<u8> {
    let mut c = Vec::with_capacity(8);
    c.extend_from_slice(&budget.to_le_bytes());
    c.extend_from_slice(&budget.to_le_bytes());
    c
}

/// `VICTORY_RTGI_BUDGET`: native RAGE 9 RTGI world-cache per-frame probe update
/// budget (`32`..=`256`, default `256`; `128` halves Primary & IrradianceCache
/// ray/shade cost cleanly with full ping-pong coherency).
pub(crate) fn parse_rtgi_budget(spec: &str) -> Option<u32> {
    spec.trim()
        .parse::<u32>()
        .ok()
        .filter(|&n| (32..=256).contains(&n) && n != 256)
}

/// `VICTORY_RT_SP_RAYS`: native ScreenProbes ray grid dimension (`2` = Rockstar
/// Tier 0 `2×2` = 4 rays/probe instead of `4×4` = 16 rays/probe).
pub(crate) fn parse_rt_sp_rays(spec: &str) -> Option<u32> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "2" | "low" => Some(2),
        _ => None,
    }
}

/// `VICTORY_RT_SP_SEC`: `0`/`off`/`low`/`tier0` sets Rockstar's native Tier-0
/// ScreenProbes secondary target flag (`BYTE [preset+0x10] = 0`).
pub(crate) fn parse_rt_sp_sec_off(spec: &str) -> bool {
    matches!(
        spec.trim().to_ascii_lowercase().as_str(),
        "0" | "off" | "false" | "low" | "tier0"
    )
}

/// `VICTORY_RT_SR_RES_SHIFT`: Stochastic Reflections per-layer resolution
/// divider shifts (`0..=2`, default `1,1,1` = half-res `/2`; e.g. `1,2,2` keeps
/// Layer 0 opaque reflections at half-res while dropping Layers 1–2 to
/// quarter-res `/4`; `2` or `2,2,2` sets all 3 layers to quarter-res).
pub(crate) fn parse_rt_sr_res_shift(spec: &str) -> Option<[u32; 3]> {
    let s = spec.trim().to_ascii_lowercase();
    if s.is_empty() || s == "off" || s == "default" {
        return None;
    }
    let shifts = if s.contains(',') {
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 3 {
            return None;
        }
        [
            parts[0].trim().parse::<u32>().ok()?,
            parts[1].trim().parse::<u32>().ok()?,
            parts[2].trim().parse::<u32>().ok()?,
        ]
    } else {
        let v = match s.as_str() {
            "quarter" => 2,
            _ => s.parse::<u32>().ok()?,
        };
        [v, v, v]
    };
    if shifts.iter().all(|&v| v <= 2) && shifts != [1, 1, 1] {
        Some(shifts)
    } else {
        None
    }
}

pub(crate) fn rt_sr_res_shift_code(shifts: [u32; 3]) -> Vec<u8> {
    let mut c = Vec::with_capacity(12);
    for v in shifts {
        c.extend_from_slice(&v.to_le_bytes());
    }
    c
}

/// `VICTORY_TESS_LOW`: `1`/`on`/`low`/`true` lowers both tessellation (`ecx=0`)
/// and deepsurfaceQuality (`edx=0`); `tess`/`tess-only`/`tess_only` disables
/// GPU tessellation (`ecx=0`) while preserving `deepsurfaceQuality` (`edx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TessLowMode {
    BothLow,
    TessOnly,
}

pub(crate) fn parse_tess_low(spec: &str) -> Option<TessLowMode> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "low" | "true" => Some(TessLowMode::BothLow),
        "tess" | "tess-only" | "tess_only" => Some(TessLowMode::TessOnly),
        _ => None,
    }
}

pub(crate) fn tess_low_code(mode: TessLowMode) -> Vec<u8> {
    let mut code = TESS_DEEPSURF_CALL.bytes.to_vec();
    code[0..6].copy_from_slice(&[0xb9, 0x00, 0x00, 0x00, 0x00, 0x90]);
    if mode == TessLowMode::BothLow {
        code[6..12].copy_from_slice(&[0xba, 0x00, 0x00, 0x00, 0x00, 0x90]);
    }
    code
}

/// `VICTORY_RT_SR_STEPS`: native Stochastic Reflections trace step budget in
/// Rockstar's 4-tier RT table (`4`..=`24`, default `24`; Rockstar Tier 0 = `12`).
pub(crate) fn parse_rt_sr_steps(spec: &str) -> Option<u32> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "low" => Some(12),
        s => s
            .parse::<u32>()
            .ok()
            .filter(|&n| (4..=24).contains(&n) && n != 24),
    }
}

/// `VICTORY_RT_SR_DIST`: native Stochastic Reflections trace distance in metres
/// (`10`..=`50`, default `50`; also scales runtime `[75, 150, 75, 75]` max
/// distances at `+0x6b4e010` proportionally).
pub(crate) fn parse_rt_sr_dist(spec: &str) -> Option<f32> {
    spec.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && (10.0..50.0).contains(v))
}

/// Encodes 3 identical `f32` preset distances for [`RT_SR_DIST_T1`] / [`RT_SR_DIST_T2`].
pub(crate) fn rt_sr_preset_dist_code(dist: f32) -> Vec<u8> {
    let mut c = Vec::with_capacity(12);
    for _ in 0..3 {
        c.extend_from_slice(&dist.to_le_bytes());
    }
    c
}

/// Encodes proportionally scaled `[75, 150, 75, 75] * (dist / 50.0)` for [`RT_SR_MAX_DIST`].
pub(crate) fn rt_sr_max_dist_values(dist: f32) -> [f32; 4] {
    let s = dist / 50.0;
    [75.0 * s, 150.0 * s, 75.0 * s, 75.0 * s]
}

pub(crate) fn rt_sr_max_dist_code(vals: [f32; 4]) -> Vec<u8> {
    let mut c = Vec::with_capacity(16);
    for v in vals {
        c.extend_from_slice(&v.to_le_bytes());
    }
    c
}

/// What goes at [`BVH_MORTON_1`]..[`BVH_MORTON_4`] to pass `false` (32-bit Morton codes).
pub(crate) fn bvh_morton32_code(site: &Site) -> Vec<u8> {
    let mut c = site.bytes.to_vec();
    c[1] = 0x00;
    c
}

/// What goes at [`BVH_TIER_CONFIG`] (9 NOPs) to fall straight into Rockstar's native Tier-0
/// BVH per-frame budget branch (`+0x325e74d`).
pub(crate) fn bvh_tier0_code() -> Vec<u8> {
    vec![0x90; BVH_TIER_CONFIG.bytes.len()]
}

/// Replaces the `0x180` (384) immediate in [`BVH_DYN_CAP_1`] (`mov r8d, imm32`) /
/// [`BVH_DYN_CAP_2`] (`mov ecx, imm32`) / [`BVH_DYN_CAP_3`] (`mov eax, imm32`).
pub(crate) fn bvh_dyn_cap_code(site: &Site, cap: u32) -> Vec<u8> {
    let mut c = site.bytes.to_vec();
    let start = c.len() - 4;
    c[start..].copy_from_slice(&cap.to_le_bytes());
    c
}

/// Replaces the hardcoded `4` tier immediate in [`RT_SHADOW_TIER`]
/// (`mov DWORD PTR [rax+0x188], tier`).
pub(crate) fn rt_shadow_tier_code(tier: u32) -> Vec<u8> {
    let mut c = RT_SHADOW_TIER.bytes.to_vec();
    c[6..10].copy_from_slice(&tier.to_le_bytes());
    c
}

/// Replaces [`RT_SHADOW_COST`] (`vmovss xmm0, [rax+0x128]; vmovss [rsp+0x19c], xmm0`)
/// with `mov DWORD PTR [rsp+0x19c], cost_bits` (11 bytes) + 6 NOPs.
pub(crate) fn rt_shadow_cost_code(cost: f32) -> Vec<u8> {
    let mut c = Vec::with_capacity(RT_SHADOW_COST.bytes.len());
    c.extend_from_slice(&[0xc7, 0x84, 0x24, 0x9c, 0x01, 0x00, 0x00]);
    c.extend_from_slice(&cost.to_bits().to_le_bytes());
    c.resize(RT_SHADOW_COST.bytes.len(), 0x90);
    c
}

/// `VICTORY_BVH_DYN_CAP`: dynamic skinned BVH entity cap per frame (`32`..=`384`,
/// default `384` = `0x180`; e.g. `192` trims dense city BVH rebuild spikes cleanly).
pub(crate) fn parse_bvh_dyn_cap(spec: &str) -> Option<u32> {
    spec.trim()
        .parse::<u32>()
        .ok()
        .filter(|&n| (32..384).contains(&n))
}

/// `VICTORY_RT_SHADOW_TIER`: native `g_ShadowMgr` (`+0xab7f990`) RT shadow quality
/// tier (`5`/`auto` unlocks Rockstar's dynamic `1` vs `4` tier; `0`..=`3` selects a
/// lower fixed native tier; `4` is the default hardcoded max).
pub(crate) fn parse_rt_shadow_tier(spec: &str) -> Option<(u32, &'static str)> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "auto" | "5" => Some((5, "auto (native dynamic)")),
        "0" | "lowest" => Some((0, "tier 0")),
        "1" | "low" => Some((1, "tier 1")),
        "2" | "med" | "medium" => Some((2, "tier 2")),
        "3" | "high" => Some((3, "tier 3")),
        _ => None,
    }
}

/// `VICTORY_RT_SHADOW_COST`: `CS_ShadowTileBalanceRTCost` threshold (`0.002`..=`0.05`,
/// default `0.002`; raising slightly shifts expensive distant tiles to cascade maps).
pub(crate) fn parse_rt_shadow_cost(spec: &str) -> Option<f32> {
    spec.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.002 && *v <= 0.05)
}

/// What goes at [`BVH_FLAGS_TABLE`] for a uniform `D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS`
/// entry (`4 = PREFER_FAST_TRACE`, `8 = PREFER_FAST_BUILD`).
pub(crate) fn bvh_flags_code(flag: u32) -> Vec<u8> {
    let mut c = Vec::with_capacity(BVH_FLAGS_TABLE.bytes.len());
    for _ in 0..3 {
        c.extend_from_slice(&flag.to_le_bytes());
    }
    c
}

/// `VICTORY_WORLD_DIST_SCALE`: either a single uniform scale (`0.05..<1.0`) or
/// three comma-separated tier scales `high,med,low` (`0.05..=1.0`, at least one
/// `< 1.0`) for `texLodScale_Mat_High/Med/Low` (`+0x7453e24/+0x7453e28/+0x7453e2c`).
pub(crate) fn parse_world_dist_scale(spec: &str) -> Option<[f32; 3]> {
    if is_off(spec) {
        return None;
    }
    let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
    let parse_one = |s: &str| {
        s.parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && (0.05..=1.0).contains(v))
    };
    let scales = match parts.as_slice() {
        [s] => {
            let v = parse_one(s)?;
            [v, v, v]
        }
        [a, b, c] => [parse_one(a)?, parse_one(b)?, parse_one(c)?],
        _ => return None,
    };
    scales.iter().any(|&v| v < 1.0).then_some(scales)
}

/// Replaces [`WORLD_LOD_DIST_SCALE`] (65 bytes at `+0x4fd06cb`) with an exact
/// 65-byte AVX sequence multiplying `[Mat_High^2, Mat_Med^2, Mat_Low^2]` by
/// `[s0^2, s1^2, s2^2] * xmm0`.
pub(crate) fn world_dist_scale_code(scales: [f32; 3]) -> Vec<u8> {
    let sq = [
        scales[0] * scales[0],
        scales[1] * scales[1],
        scales[2] * scales[2],
    ];
    let table_disp =
        (WORLD_LOD_TABLE_RVA as i64 - (WORLD_LOD_DIST_SCALE.at + 39) as i64) as i32;
    let mut code = Vec::with_capacity(WORLD_LOD_DIST_SCALE.bytes.len());
    // vshufps xmm0, xmm0, xmm0, 0
    code.extend_from_slice(&[0xc5, 0xf8, 0xc6, 0xc0, 0x00]);
    // movabs rax, (sq[1] << 32) | sq[0]
    code.extend_from_slice(&[0x48, 0xb8]);
    code.extend_from_slice(&sq[0].to_bits().to_le_bytes());
    code.extend_from_slice(&sq[1].to_bits().to_le_bytes());
    // vmovq xmm2, rax
    code.extend_from_slice(&[0xc4, 0xe1, 0xf9, 0x6e, 0xd0]);
    // mov eax, sq[2]
    code.push(0xb8);
    code.extend_from_slice(&sq[2].to_bits().to_le_bytes());
    // vpinsrd xmm2, xmm2, eax, 2
    code.extend_from_slice(&[0xc4, 0xe3, 0x69, 0x22, 0xd0, 0x02]);
    // vmovups xmm1, [rip + table_disp] (RIP = at + 39 -> WORLD_LOD_TABLE_RVA)
    code.extend_from_slice(&[0xc5, 0xf8, 0x10, 0x0d]);
    code.extend_from_slice(&table_disp.to_le_bytes());
    // vmulps xmm1, xmm1, xmm1 ; vmulps xmm1, xmm1, xmm2 ; vmulps xmm1, xmm1, xmm0
    code.extend_from_slice(&[0xc5, 0xf0, 0x59, 0xc9]);
    code.extend_from_slice(&[0xc5, 0xf0, 0x59, 0xca]);
    code.extend_from_slice(&[0xc5, 0xf0, 0x59, 0xc8]);
    // mov rax, [rdi] ; vmovlps [rax], xmm1 ; vextractps [rax+8], xmm1, 2
    code.extend_from_slice(&[0x48, 0x8b, 0x07]);
    code.extend_from_slice(&[0xc5, 0xf8, 0x13, 0x08]);
    code.extend_from_slice(&[0xc4, 0xe3, 0x79, 0x17, 0x48, 0x08, 0x02]);
    debug_assert_eq!(code.len(), WORLD_LOD_DIST_SCALE.bytes.len());
    code
}

/// `VICTORY_STOCH_REFLECT`: `0`/`off` disables Stochastic Reflections at the
/// engine level; `1`..=`3` lowers the quality tier at `+0x6b4e030`.
pub(crate) fn parse_stoch_reflect(spec: &str) -> Option<u32> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "0" | "off" | "false" => Some(0),
        "1" | "low" => Some(1),
        "2" | "med" => Some(2),
        "3" | "high" => Some(3),
        _ => None,
    }
}

/// `VICTORY_BVH_FLAGS`: `fast_trace`/`trace` (`4`) or `fast_build`/`build` (`8`).
pub(crate) fn parse_bvh_flags(spec: &str) -> Option<(u32, &'static str)> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "fast_trace" | "trace" | "4" => Some((4, "PREFER_FAST_TRACE")),
        "fast_build" | "build" | "8" => Some((8, "PREFER_FAST_BUILD")),
        _ => None,
    }
}

/// A number in `range`; unset, empty, `0` or `off` is `None` (the title's
/// own value), as is anything else (said why).
fn asked(var: &str, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
    let spec = std::env::var(var).ok()?;
    let value = parse(&spec, range.clone());
    if value.is_none() && !is_off(&spec) {
        eprintln!(
            "VIctory: {var}={spec}: expected {} to {}, or 0/off for the title's own",
            range.start(),
            range.end()
        );
    }
    value
}

fn is_off(spec: &str) -> bool {
    let s = spec.trim();
    s.is_empty() || s == "0" || s.eq_ignore_ascii_case("off")
}

pub(crate) fn parse(spec: &str, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
    if is_off(spec) {
        return None;
    }
    spec.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v != 0.0 && range.contains(v))
}

/// `VICTORY_LOD_SCALE=<s>`, 0.05 to 1.0 (Hydra's preset: 0.35, then 0.25).
pub(crate) fn asked_lod_scale() -> Option<f32> {
    asked("VICTORY_LOD_SCALE", 0.05..=1.0)
}

/// `VICTORY_SMALL_CULL=<t>`, 0.25 to 16 (the title's own 1.0; Hydra's
/// preset: 2.5, then 3.5).
pub(crate) fn asked_small_cull() -> Option<f32> {
    asked("VICTORY_SMALL_CULL", 0.25..=128.0)
}

/// `VICTORY_SECONDARY_SMALL_CULL=<t>`, `0.25..=128.0`: overrides small-object
/// culling exclusively on the 5 secondary visibility scan passes
/// (`Pass2..Pass6`), keeping Main Camera (`Pass1`) at `VICTORY_SMALL_CULL`.
pub(crate) fn asked_secondary_small_cull() -> Option<f32> {
    asked("VICTORY_SECONDARY_SMALL_CULL", 0.25..=128.0)
}

/// `VICTORY_VEHICLE_LOD_BIAS=<b>`, -2 to 4 (the title's own 0.0; Hydra's
/// preset: 0.5, then 1.5).
pub(crate) fn asked_vehicle_lod_bias() -> Option<f32> {
    asked("VICTORY_VEHICLE_LOD_BIAS", -2.0..=4.0)
}

/// `VICTORY_CATEGORY_LOD_SCALE=<s>`, `0.15`..<`1.0`: scales the 22
/// per-category `g_LodScale` slots (`+0xa15e080..+0xa15e0ff`) that
/// `CSceneLodScale::Update` copies without `VICTORY_LOD_SCALE`.
pub(crate) fn parse_category_lod_scale(spec: &str) -> Option<f32> {
    parse(spec, G_LOD_SCALE_MIN..=1.0).filter(|&s| s < 1.0)
}

pub(crate) fn asked_category_lod_scale() -> Option<f32> {
    let spec = std::env::var("VICTORY_CATEGORY_LOD_SCALE").ok()?;
    let value = parse_category_lod_scale(&spec);
    if value.is_none() && !is_off(&spec) && spec.trim() != "1" && spec.trim() != "1.0" {
        eprintln!(
            "VIctory: VICTORY_CATEGORY_LOD_SCALE={spec}: expected {G_LOD_SCALE_MIN} to <1.0, or 0/off for the title's own"
        );
    }
    value
}

/// Scales a single platform `g_LodScale` slot value while respecting the
/// safe visibility floor [`G_LOD_SCALE_MIN`].
pub(crate) fn scale_category_lod(orig: f32, scale: f32) -> Option<f32> {
    if !orig.is_finite() || orig <= 0.0 || orig > 4.0 || !scale.is_finite() || !(G_LOD_SCALE_MIN..1.0).contains(&scale) {
        return None;
    }
    let floor = G_LOD_SCALE_MIN.min(orig);
    Some((orig * scale).clamp(floor, orig))
}

#[cfg(windows)]
unsafe fn site_matches(base: usize, size: usize, site: &Site) -> bool {
    let Some(end) = site.at.checked_add(site.bytes.len()) else {
        return false;
    };
    if end > size {
        return false;
    }
    // SAFETY: caller promises `[base..base + size]` is mapped.
    let actual = unsafe { std::slice::from_raw_parts((base + site.at) as *const u8, site.bytes.len()) };
    actual == site.bytes
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum HeldValue {
    Float(f32),
    U32(u32),
}

#[cfg(windows)]
impl HeldValue {
    fn bits(self) -> u32 {
        match self {
            HeldValue::Float(v) => v.to_bits(),
            HeldValue::U32(v) => v,
        }
    }
}

/// Keeps `held` (globals by their offsets, and their values) at those values,
/// and optionally scales Rockstar's 22 non-global `g_LodScale` category slots
/// once `g_LodScale_Init_Platform` populates `+0xa15e080..+0xa15e0ff`:
/// looked at twice a second, put back if the title stored another, and said
/// the first times.
#[cfg(windows)]
fn hold(base: usize, held: Vec<(usize, HeldValue)>, category_lod_scale: Option<f32>) {
    let spawned = std::thread::Builder::new()
        .name("victory-lod".into())
        .spawn(move || {
            let mut said = 0;
            let mut cat_written = [None::<u32>; G_LOD_SCALE_NON_GLOBAL_SLOTS.len()];
            let mut cat_logged = false;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                for &(offset, value) in &held {
                    let at = (base + offset) as *mut u32;
                    let want = value.bits();
                    // SAFETY: an aligned global in the data of the title's
                    // image, which stays mapped; the title reads and writes
                    // it with plain 32-bit loads and stores as well.
                    let was_bits = unsafe { at.read_volatile() };
                    if was_bits == want {
                        continue;
                    }
                    // SAFETY: as above.
                    unsafe { at.write_volatile(want) };
                    if said < 16 {
                        said += 1;
                        match value {
                            HeldValue::Float(now) => tracing::info!(
                                global = format_args!("{offset:#x}"),
                                was = f32::from_bits(was_bits),
                                now,
                                "detail: put back to what was asked"
                            ),
                            HeldValue::U32(now) => tracing::info!(
                                global = format_args!("{offset:#x}"),
                                was = was_bits,
                                now,
                                "detail: put back to what was asked"
                            ),
                        }
                    }
                }
                if let Some(scale) = category_lod_scale {
                    let mut updated = 0usize;
                    for (idx, &slot) in G_LOD_SCALE_NON_GLOBAL_SLOTS.iter().enumerate() {
                        let offset = G_LOD_SCALE_BASE + slot * 4;
                        let at = (base + offset) as *mut u32;
                        // SAFETY: aligned float in `+0xa15e080..+0xa15e0ff`
                        // inside the mapped title image (build-verified via
                        // `G_LOD_SCALE_INIT_CALL`).
                        let was_bits = unsafe { at.read_volatile() };
                        if was_bits == 0 || cat_written[idx] == Some(was_bits) {
                            continue;
                        }
                        if let Some(scaled) = scale_category_lod(f32::from_bits(was_bits), scale) {
                            let want = scaled.to_bits();
                            if want != was_bits {
                                // SAFETY: as above.
                                unsafe { at.write_volatile(want) };
                                updated += 1;
                            }
                            cat_written[idx] = Some(want);
                        }
                    }
                    if updated > 0 && !cat_logged {
                        cat_logged = true;
                        tracing::info!(
                            scale,
                            slots = updated,
                            "detail: scaled non-global g_LodScale category slots"
                        );
                    }
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "detail: no thread to keep the values asked for");
    }
}

/// What a switch asks: the place, its code, its value for the log, and the
/// globals kept at their values.
#[cfg(windows)]
type Asked = (&'static Site, Vec<u8>, String, Vec<(usize, HeldValue)>);

/// Applies what the switches ask for, and keeps it so ([`hold`]); a line
/// each in the log and on standard output.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize) {
    let mut asked: Vec<Asked> = Vec::new();
    if let Some(s) = asked_lod_scale() {
        let metres = s.clamp(0.0, 1.0) * 950.0 + 50.0;
        asked.push((
            &LOD_SCALE,
            lod_scale_code(s),
            format!("{s} ({metres:.0} m)"),
            vec![
                (LOD_SCALE_GLOBAL, HeldValue::Float(s)),
                (LOD_METRES_GLOBAL, HeldValue::Float(metres)),
            ],
        ));
    }
    if let Some(t) = asked_small_cull() {
        asked.push((
            &SMALL_CULL,
            small_cull_code(t),
            format!("{t}"),
            vec![(SMALL_CULL_GLOBAL, HeldValue::Float(t))],
        ));
    }
    if let Some(t) = asked_secondary_small_cull() {
        let label = format!("{t}");
        for site in [
            &SECONDARY_SMALL_CULL_1,
            &SECONDARY_SMALL_CULL_2,
            &SECONDARY_SMALL_CULL_3,
            &SECONDARY_SMALL_CULL_4,
            &SECONDARY_SMALL_CULL_5,
        ] {
            asked.push((
                site,
                secondary_small_cull_code(site, t),
                label.clone(),
                Vec::new(),
            ));
        }
    }
    if let Some(b) = asked_vehicle_lod_bias() {
        asked.push((
            &VEHICLE_LOD_BIAS,
            vehicle_lod_bias_code(b),
            format!("{b}"),
            vec![(VEHICLE_LOD_BIAS_GLOBAL, HeldValue::Float(b))],
        ));
    }
    if let Ok(spec) = std::env::var("VICTORY_LOW_SHADOWS") {
        let s = spec.trim().to_ascii_lowercase();
        let mut code = SHADOW_RES.bytes.to_vec();
        let label = match s.as_str() {
            "512" | "micro" => {
                code[7..12].copy_from_slice(&[0xbe, 0x00, 0x02, 0x00, 0x00]);
                code[12..19].copy_from_slice(&[0xba, 0x01, 0x00, 0x00, 0x00, 0xeb, 0x0b]);
                Some("512px")
            }
            "768" => {
                code[7..12].copy_from_slice(&[0xbe, 0x00, 0x03, 0x00, 0x00]);
                code[12..19].copy_from_slice(&[0xba, 0x01, 0x00, 0x00, 0x00, 0xeb, 0x0b]);
                Some("768px")
            }
            "2" | "1024" | "ultra" => {
                code[12..19].copy_from_slice(&[0xba, 0x01, 0x00, 0x00, 0x00, 0xeb, 0x0b]);
                Some("1024px")
            }
            "1" | "1280" | "low" => {
                code[12..19].copy_from_slice(&[0xba, 0x01, 0x00, 0x00, 0x00, 0x89, 0xd0]);
                Some("1280px")
            }
            "1536" | "med" => {
                code[12..19].copy_from_slice(&[0xba, 0x00, 0x00, 0x00, 0x00, 0x89, 0xd0]);
                Some("1536px")
            }
            "2048" | "high" => {
                code[12..19].copy_from_slice(&[0xba, 0x02, 0x00, 0x00, 0x00, 0x89, 0xd0]);
                Some("2048px")
            }
            _ => None,
        };
        if let Some(label) = label {
            asked.push((&SHADOW_RES, code, label.to_owned(), Vec::new()));
        }
    }
    if let Some(cascades) = std::env::var("VICTORY_SHADOW_CASCADES")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|&c| (1..=3).contains(&c))
    {
        let mut code = SHADOW_CASCADE_COUNT.bytes.to_vec();
        code[6..10].copy_from_slice(&cascades.to_le_bytes());
        asked.push((
            &SHADOW_CASCADE_COUNT,
            code,
            format!("{cascades}"),
            Vec::new(),
        ));
    }
    if let Ok(spec) = std::env::var("VICTORY_SHADOW_DIST") {
        let parse_dist = |s: &str| -> Option<f32> {
            let t = s.trim().to_ascii_lowercase();
            match t.as_str() {
                "low" | "min" | "off" => Some(0.0),
                _ => t
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && (0.0..=1.0).contains(v)),
            }
        };
        let s = spec.trim();
        let parsed = if let Some((a, b)) = s.split_once('-').or_else(|| s.split_once(',')) {
            parse_dist(a).zip(parse_dist(b))
        } else {
            parse_dist(s).map(|v| (v, v))
        };
        if let Some((ext, cascades)) = parsed {
            // Sets xmm1 = val, xmm0 = 0.0; the following `vandnps xmm0, xmm0, xmm1`
            // then loads `val` cleanly into xmm0 for the engine's lerp(min, max, val).
            let clamp_val_code = |val: f32, len: usize| -> Vec<u8> {
                let mut c = Vec::with_capacity(len);
                c.push(0xb8);
                c.extend(val.to_bits().to_le_bytes());
                c.extend([0xc5, 0xf9, 0x6e, 0xc8]); // vmovd xmm1, eax
                c.extend([0xc5, 0xf8, 0x57, 0xc0]); // vxorps xmm0, xmm0, xmm0
                c.resize(len, 0x90);
                c
            };
            asked.push((
                &SHADOW_DIST_EXT,
                clamp_val_code(ext, SHADOW_DIST_EXT.bytes.len()),
                format!("{ext:.2}"),
                Vec::new(),
            ));
            asked.push((
                &SHADOW_DIST_CASCADES,
                clamp_val_code(cascades, SHADOW_DIST_CASCADES.bytes.len()),
                format!("{cascades:.2}"),
                Vec::new(),
            ));
        }
    }
    if let Some(n) = std::env::var("VICTORY_MAX_TEX_UPGRADES")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|&n| (1..=16).contains(&n))
    {
        let mut code = MAX_TEX_UPGRADES.bytes.to_vec();
        code[0] = 0xb8;
        code[1..5].copy_from_slice(&n.to_le_bytes());
        code[5] = 0x90;
        asked.push((&MAX_TEX_UPGRADES, code, format!("{n}"), Vec::new()));
    }
    let ecx_imm = |site: &Site, tier: u32| -> Vec<u8> {
        let mut c = site.bytes.to_vec();
        c[0] = 0xb9;
        c[1..5].copy_from_slice(&tier.to_le_bytes());
        c[5] = 0x90;
        c
    };
    if std::env::var("VICTORY_GRASS_SHADOWS")
        .ok()
        .is_some_and(|s| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "0" | "off" | "low" | "false"
            )
        })
    {
        asked.push((
            &SHADOW_GRASS_CALL,
            ecx_imm(&SHADOW_GRASS_CALL, 0),
            "off".into(),
            Vec::new(),
        ));
    }
    if std::env::var("VICTORY_SHADOW_EXTRAS")
        .ok()
        .is_some_and(|s| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "0" | "off" | "false"
            )
        })
    {
        let mut code = SHADOW_ALPHA_PARTICLE.bytes.to_vec();
        code[0..6].copy_from_slice(&[0xb1, 0x00, 0x90, 0x90, 0x90, 0x90]);
        code[20..26].copy_from_slice(&[0xb0, 0x00, 0x90, 0x90, 0x90, 0x90]);
        asked.push((&SHADOW_ALPHA_PARTICLE, code, "off".into(), Vec::new()));
    }
    if std::env::var("VICTORY_LOW_VOLUMETRIC")
        .ok()
        .is_some_and(|s| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "1" | "on" | "low" | "128"
            )
        })
    {
        let mut code = VOLUMETRIC_RES.bytes.to_vec();
        code[16..19].copy_from_slice(&[0x90, 0x90, 0x90]);
        asked.push((&VOLUMETRIC_RES, code, "128px/7mips".into(), Vec::new()));
    }
    if let Some(tier) = std::env::var("VICTORY_VOLUMETRIC_QUALITY")
        .ok()
        .and_then(|s| match s.trim().to_ascii_lowercase().as_str() {
            "0" | "low" => Some(0u32),
            "1" | "med" => Some(1),
            "2" | "high" => Some(2),
            "3" | "ultra" => Some(3),
            _ => None,
        })
    {
        asked.push((
            &VOL_RAYMARCH_CALL,
            ecx_imm(&VOL_RAYMARCH_CALL, tier),
            format!("{tier}"),
            Vec::new(),
        ));
        asked.push((
            &VOL_LIGHT_CALL,
            ecx_imm(&VOL_LIGHT_CALL, tier),
            format!("{tier}"),
            Vec::new(),
        ));
    }
    if std::env::var("VICTORY_TREE_TESS").ok().is_some_and(|s| {
        matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "false"
        )
    }) {
        let mut code = TREE_TESS_CALL.bytes.to_vec();
        code[0..6].copy_from_slice(&[0xb1, 0x00, 0x90, 0x90, 0x90, 0x90]);
        asked.push((&TREE_TESS_CALL, code, "off".into(), Vec::new()));
    }
    if let Some(tier) = std::env::var("VICTORY_TREE_QUALITY").ok().and_then(|s| {
        match s.trim().to_ascii_lowercase().as_str() {
            "0" | "low" => Some(0u32),
            "1" | "med" => Some(1),
            "2" | "high" => Some(2),
            "3" | "ultra" => Some(3),
            _ => None,
        }
    }) {
        asked.push((
            &TREE_QUAL_1_CALL,
            ecx_imm(&TREE_QUAL_1_CALL, tier),
            format!("{tier}"),
            Vec::new(),
        ));
        asked.push((
            &TREE_QUAL_2_CALL,
            ecx_imm(&TREE_QUAL_2_CALL, tier),
            format!("{tier}"),
            Vec::new(),
        ));
    }
    if std::env::var("VICTORY_FOLIAGE_TIER")
        .ok()
        .is_some_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "0" | "low" | "off"))
    {
        asked.push((
            &FOLIAGE_LOD_TIER,
            ecx_imm(&FOLIAGE_LOD_TIER, 0),
            "0".into(),
            Vec::new(),
        ));
    }
    if let Some(mode) = std::env::var("VICTORY_TESS_LOW")
        .ok()
        .as_deref()
        .and_then(parse_tess_low)
    {
        let label = match mode {
            TessLowMode::BothLow => "low",
            TessLowMode::TessOnly => "tess-only (deepsurface kept)",
        };
        asked.push((
            &TESS_DEEPSURF_CALL,
            tess_low_code(mode),
            label.into(),
            Vec::new(),
        ));
    }
    if std::env::var("VICTORY_ITER_TIER")
        .ok()
        .is_some_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "0" | "low" | "off"))
    {
        let mut code = SUBSYSTEM_ITER_TIER.bytes.to_vec();
        code[0..9].copy_from_slice(&[0x31, 0xc9, 0x31, 0xd2, 0x90, 0x90, 0x90, 0x90, 0x90]);
        asked.push((&SUBSYSTEM_ITER_TIER, code, "0".into(), Vec::new()));
    }
    if let Some(scales) = std::env::var("VICTORY_WORLD_DIST_SCALE")
        .ok()
        .as_deref()
        .and_then(parse_world_dist_scale)
    {
        let label = if scales[0] == scales[1] && scales[1] == scales[2] {
            format!("{:.2}", scales[0])
        } else {
            format!("{:.2},{:.2},{:.2}", scales[0], scales[1], scales[2])
        };
        asked.push((
            &WORLD_LOD_DIST_SCALE,
            world_dist_scale_code(scales),
            label,
            Vec::new(),
        ));
    }
    if let Some(mode) = std::env::var("VICTORY_STOCH_REFLECT")
        .ok()
        .as_deref()
        .and_then(parse_stoch_reflect)
    {
        if mode == 0 {
            asked.push((
                &STOCH_REFLECT_ACTIVE,
                stoch_reflect_off_code(),
                "off".into(),
                Vec::new(),
            ));
        } else {
            let bytes = mode.to_le_bytes().to_vec();
            asked.push((
                &RT_SR_QUALITY_T1,
                bytes.clone(),
                format!("tier {mode}"),
                Vec::new(),
            ));
            asked.push((
                &RT_SR_QUALITY_T2,
                bytes.clone(),
                format!("tier {mode}"),
                Vec::new(),
            ));
            asked.push((
                &STOCH_REFLECT_QUALITY,
                bytes,
                format!("tier {mode}"),
                vec![(STOCH_REFLECT_QUALITY.at, HeldValue::U32(mode))],
            ));
        }
    }
    if let Some(dim) = std::env::var("VICTORY_RT_SP_RAYS")
        .ok()
        .as_deref()
        .and_then(parse_rt_sp_rays)
    {
        let bytes = dim.to_le_bytes().to_vec();
        let label = format!("{dim}x{dim} rays/probe");
        asked.push((&RT_SP_RAYS_T1, bytes.clone(), label.clone(), Vec::new()));
        asked.push((&RT_SP_RAYS_T2, bytes, label, Vec::new()));
    }
    if std::env::var("VICTORY_RT_SP_SEC")
        .ok()
        .is_some_and(|s| parse_rt_sp_sec_off(&s))
    {
        let bytes = vec![0x00, 0x01, 0x00, 0x00];
        asked.push((
            &RT_SP_SEC_T1,
            bytes.clone(),
            "tier 0 (secondary target off)".into(),
            Vec::new(),
        ));
        asked.push((
            &RT_SP_SEC_T2,
            bytes,
            "tier 0 (secondary target off)".into(),
            Vec::new(),
        ));
    }
    if let Some(shifts) = std::env::var("VICTORY_RT_SR_RES_SHIFT")
        .ok()
        .as_deref()
        .and_then(parse_rt_sr_res_shift)
    {
        let bytes = rt_sr_res_shift_code(shifts);
        let label = format!(
            "/{},/{},/{} (shifts {},{},{})",
            1u32 << shifts[0],
            1u32 << shifts[1],
            1u32 << shifts[2],
            shifts[0],
            shifts[1],
            shifts[2]
        );
        asked.push((
            &RT_SR_RES_SHIFT_T1,
            bytes.clone(),
            label.clone(),
            Vec::new(),
        ));
        asked.push((&RT_SR_RES_SHIFT_T2, bytes, label, Vec::new()));
    }
    if std::env::var("VICTORY_RT_WC_LOW").ok().is_some_and(|s| {
        matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "1" | "on" | "true" | "low" | "3"
        )
    }) {
        let bytes = 3u32.to_le_bytes().to_vec();
        asked.push((
            &RT_WC_TIER_T1,
            bytes.clone(),
            "tier 0 (3072/24576 probes)".into(),
            Vec::new(),
        ));
        asked.push((
            &RT_WC_TIER_T2,
            bytes,
            "tier 0 (3072/24576 probes)".into(),
            Vec::new(),
        ));
    }
    if let Some(steps) = std::env::var("VICTORY_RT_SR_STEPS")
        .ok()
        .as_deref()
        .and_then(parse_rt_sr_steps)
    {
        let bytes = steps.to_le_bytes().to_vec();
        asked.push((
            &RT_SR_STEPS_T1,
            bytes.clone(),
            format!("{steps} steps"),
            Vec::new(),
        ));
        asked.push((&RT_SR_STEPS_T2, bytes, format!("{steps} steps"), Vec::new()));
    }
    if let Some(dist) = std::env::var("VICTORY_RT_SR_DIST")
        .ok()
        .as_deref()
        .and_then(parse_rt_sr_dist)
    {
        let preset_code = rt_sr_preset_dist_code(dist);
        asked.push((
            &RT_SR_DIST_T1,
            preset_code.clone(),
            format!("{dist:.0} m"),
            Vec::new(),
        ));
        asked.push((
            &RT_SR_DIST_T2,
            preset_code,
            format!("{dist:.0} m"),
            Vec::new(),
        ));
        let max_vals = rt_sr_max_dist_values(dist);
        asked.push((
            &RT_SR_MAX_DIST,
            rt_sr_max_dist_code(max_vals),
            format!("{:.0}/{:.0} m", max_vals[0], max_vals[1]),
            vec![
                (RT_SR_MAX_DIST.at, HeldValue::Float(max_vals[0])),
                (RT_SR_MAX_DIST.at + 4, HeldValue::Float(max_vals[1])),
                (RT_SR_MAX_DIST.at + 8, HeldValue::Float(max_vals[2])),
                (RT_SR_MAX_DIST.at + 12, HeldValue::Float(max_vals[3])),
            ],
        ));
    }
    if let Some(budget) = std::env::var("VICTORY_RTGI_BUDGET")
        .ok()
        .as_deref()
        .and_then(parse_rtgi_budget)
    {
        asked.push((
            &RTGI_PRIMARY_BUDGET,
            rtgi_budget_code(budget),
            format!("{budget}/frame"),
            vec![
                (RTGI_PRIMARY_BUDGET.at, HeldValue::U32(budget)),
                (RTGI_PRIMARY_BUDGET.at + 4, HeldValue::U32(budget)),
            ],
        ));
        asked.push((
            &RTGI_IRRADIANCE_BUDGET,
            rtgi_budget_code(budget),
            format!("{budget}/frame"),
            vec![
                (RTGI_IRRADIANCE_BUDGET.at, HeldValue::U32(budget)),
                (RTGI_IRRADIANCE_BUDGET.at + 4, HeldValue::U32(budget)),
            ],
        ));
    }
    if std::env::var("VICTORY_RT_SR_ROUGHNESS")
        .ok()
        .is_some_and(|s| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "1" | "on" | "true" | "low" | "tier0" | "0"
            )
        })
    {
        let bytes = RT_SR_ROUGHNESS_T0_BYTES.to_vec();
        asked.push((
            &RT_SR_ROUGHNESS_T1,
            bytes.clone(),
            "tier 0 (0.2/0.5)".into(),
            Vec::new(),
        ));
        asked.push((
            &RT_SR_ROUGHNESS_T2,
            bytes,
            "tier 0 (0.2/0.5)".into(),
            Vec::new(),
        ));
    }
    if std::env::var("VICTORY_BVH_MORTON32").ok().is_some_and(|s| {
        matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "1" | "on" | "true" | "32"
        )
    }) {
        for site in [&BVH_MORTON_1, &BVH_MORTON_2, &BVH_MORTON_3, &BVH_MORTON_4] {
            asked.push((site, bvh_morton32_code(site), "32-bit".into(), Vec::new()));
        }
    }
    if std::env::var("VICTORY_BVH_TIER").ok().is_some_and(|s| {
        matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "0" | "low" | "tier0"
        )
    }) {
        asked.push((
            &BVH_TIER_CONFIG,
            bvh_tier0_code(),
            "tier 0 (1MB dyn / -25% build)".into(),
            Vec::new(),
        ));
    }
    if let Some(cap) = std::env::var("VICTORY_BVH_DYN_CAP")
        .ok()
        .as_deref()
        .and_then(parse_bvh_dyn_cap)
    {
        let label = format!("{cap}/frame");
        for site in [&BVH_DYN_CAP_1, &BVH_DYN_CAP_2, &BVH_DYN_CAP_3] {
            asked.push((
                site,
                bvh_dyn_cap_code(site, cap),
                label.clone(),
                Vec::new(),
            ));
        }
    }
    if let Some((tier, label)) = std::env::var("VICTORY_RT_SHADOW_TIER")
        .ok()
        .as_deref()
        .and_then(parse_rt_shadow_tier)
    {
        asked.push((
            &RT_SHADOW_TIER,
            rt_shadow_tier_code(tier),
            label.into(),
            Vec::new(),
        ));
    }
    if let Some(cost) = std::env::var("VICTORY_RT_SHADOW_COST")
        .ok()
        .as_deref()
        .and_then(parse_rt_shadow_cost)
    {
        asked.push((
            &RT_SHADOW_COST,
            rt_shadow_cost_code(cost),
            format!("{cost:.4}"),
            Vec::new(),
        ));
    }
    if let Some((flag, label)) = std::env::var("VICTORY_BVH_FLAGS")
        .ok()
        .as_deref()
        .and_then(parse_bvh_flags)
    {
        asked.push((
            &BVH_FLAGS_TABLE,
            bvh_flags_code(flag),
            label.into(),
            Vec::new(),
        ));
    }
    let mut held = Vec::new();
    for (site, code, value, globals) in asked {
        // SAFETY: the caller's promise.
        let done = unsafe { crate::resolution::write(base, size, site, &code) };
        let offset = format!("{:#x}", site.at);
        match done {
            Patched::Done => {
                tracing::info!(site = %offset, what = site.what, value, "detail: patched")
            }
            Patched::Differs => {
                tracing::warn!(site = %offset, what = site.what, "detail: not patched, the title's bytes there are not the ones expected (another build?)")
            }
            Patched::Failed(why) => {
                tracing::warn!(site = %offset, what = site.what, why, "detail: not patched")
            }
        }
        println!(
            "detail: {} ({value}) at title+{offset}: {done:?}",
            site.what
        );
        // (Only in the build whose code writes these globals.)
        if done == Patched::Done {
            held.extend(globals);
        }
    }
    let category_lod_scale = asked_category_lod_scale().and_then(|scale| {
        let table_end = G_LOD_SCALE_BASE.checked_add(32 * 4)?;
        // SAFETY: the caller's promise that `[base..base + size]` is mapped.
        if table_end <= size && unsafe { site_matches(base, size, &G_LOD_SCALE_INIT_CALL) } {
            tracing::info!(
                site = format_args!("{:#x}", G_LOD_SCALE_INIT_CALL.at),
                what = G_LOD_SCALE_INIT_CALL.what,
                scale,
                slots = G_LOD_SCALE_NON_GLOBAL_SLOTS.len(),
                "detail: armed category LOD scale"
            );
            println!(
                "detail: category LOD scale ({scale} on {} non-global slots) at title+{:#x}: Armed",
                G_LOD_SCALE_NON_GLOBAL_SLOTS.len(),
                G_LOD_SCALE_BASE
            );
            Some(scale)
        } else {
            tracing::warn!(
                site = format_args!("{:#x}", G_LOD_SCALE_INIT_CALL.at),
                what = G_LOD_SCALE_INIT_CALL.what,
                "detail: category LOD scale skipped, title bytes differ (another build?)"
            );
            None
        }
    });
    if !held.is_empty() || category_lod_scale.is_some() {
        hold(base, held, category_lod_scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the `rel32` ending at `end` of `code` placed at `at` points.
    fn target(at: usize, code: &[u8], end: usize) -> usize {
        (at as i64
            + end as i64
            + i64::from(i32::from_le_bytes(code[end - 4..end].try_into().unwrap())))
            as usize
    }

    #[test]
    fn the_places_are_the_titles_reads_of_its_settings() {
        // Each stores (or calls) where the module says.
        assert_eq!(target(LOD_SCALE.at, LOD_SCALE.bytes, 16), LOD_SCALE_GLOBAL);
        assert_eq!(
            target(SMALL_CULL.at, SMALL_CULL.bytes, 16),
            SMALL_CULL_GLOBAL
        );
        assert_eq!(
            target(VEHICLE_LOD_BIAS.at, VEHICLE_LOD_BIAS.bytes, 13),
            VEHICLE_LOD_BIAS_SETTER
        );
        // Inside ApplySettings, after the output size block `crate::resolution` changes.
        let output_end = crate::resolution::OUTPUT.at + crate::resolution::OUTPUT.bytes.len();
        assert!(
            [LOD_SCALE.at, SMALL_CULL.at, VEHICLE_LOD_BIAS.at]
                .iter()
                .all(|&at| at >= output_end)
        );
    }

    #[test]
    fn the_codes_store_the_value_where_the_title_did() {
        let lod = lod_scale_code(0.35);
        assert_eq!(lod.len(), LOD_SCALE.bytes.len());
        assert_eq!(lod[0], 0xb8);
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(lod[1..5].try_into().unwrap())),
            0.35
        );
        assert_eq!(lod[5..7], [0x89, 0x05]);
        assert_eq!(target(LOD_SCALE.at, &lod, 11), LOD_SCALE_GLOBAL);
        assert_eq!(
            lod[11..],
            [0xc5, 0xf9, 0x6e, 0xc0, 0x90],
            "vmovd xmm0, eax ; nop"
        );

        for (site, global, code) in [
            (&SMALL_CULL, SMALL_CULL_GLOBAL, small_cull_code(2.5)),
            (
                &VEHICLE_LOD_BIAS,
                VEHICLE_LOD_BIAS_GLOBAL,
                vehicle_lod_bias_code(-0.5),
            ),
        ] {
            assert_eq!(code.len(), site.bytes.len());
            assert_eq!(code[..2], [0xc7, 0x05], "mov dword [rip+d], imm32");
            // The displacement counts from the end of the 10-byte instruction.
            let disp = i32::from_le_bytes(code[2..6].try_into().unwrap());
            assert_eq!((site.at as i64 + 10 + i64::from(disp)) as usize, global);
            assert!(code[10..].iter().all(|&b| b == 0x90));
        }
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(
                small_cull_code(2.5)[6..10].try_into().unwrap()
            )),
            2.5
        );
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(
                vehicle_lod_bias_code(-0.5)[6..10].try_into().unwrap()
            )),
            -0.5
        );
    }

    #[test]
    fn switches_parse() {
        assert_eq!(parse("0.35", 0.05..=1.0), Some(0.35));
        assert_eq!(parse(" 1 ", 0.05..=1.0), Some(1.0));
        assert_eq!(parse("0", 0.05..=1.0), None);
        assert_eq!(parse("off", 0.05..=1.0), None);
        assert_eq!(parse("", 0.05..=1.0), None);
        assert_eq!(parse("1.5", 0.05..=1.0), None);
        assert_eq!(parse("0.01", 0.05..=1.0), None);
        assert_eq!(parse("nan", 0.05..=1.0), None);
        assert_eq!(parse("-0.5", -2.0..=4.0), Some(-0.5));
        assert_eq!(parse("3.5", 0.25..=16.0), Some(3.5));
        assert_eq!(parse_stoch_reflect("0"), Some(0));
        assert_eq!(parse_stoch_reflect("off"), Some(0));
        assert_eq!(parse_stoch_reflect("1"), Some(1));
        assert_eq!(parse_stoch_reflect("2"), Some(2));
        assert_eq!(parse_stoch_reflect("4"), None);
        assert_eq!(parse_bvh_flags("fast_trace"), Some((4, "PREFER_FAST_TRACE")));
        assert_eq!(parse_bvh_flags("fast_build"), Some((8, "PREFER_FAST_BUILD")));
        assert_eq!(parse_bvh_flags("none"), None);
        assert_eq!(parse_rtgi_budget("128"), Some(128));
        assert_eq!(parse_rtgi_budget("64"), Some(64));
        assert_eq!(parse_rtgi_budget("256"), None);
        assert_eq!(parse_rtgi_budget("16"), None);
        assert_eq!(parse_rt_sp_rays("2"), Some(2));
        assert_eq!(parse_rt_sp_rays("low"), Some(2));
        assert_eq!(parse_rt_sp_rays("4"), None);
        assert!(parse_rt_sp_sec_off("0"));
        assert!(parse_rt_sp_sec_off("off"));
        assert!(parse_rt_sp_sec_off("tier0"));
        assert!(!parse_rt_sp_sec_off("1"));
        assert!(!parse_rt_sp_sec_off("on"));
        assert_eq!(parse_rt_sr_res_shift("1,2,2"), Some([1, 2, 2]));
        assert_eq!(parse_rt_sr_res_shift("2,2,2"), Some([2, 2, 2]));
        assert_eq!(parse_rt_sr_res_shift("2"), Some([2, 2, 2]));
        assert_eq!(parse_rt_sr_res_shift("quarter"), Some([2, 2, 2]));
        assert_eq!(parse_rt_sr_res_shift("1,1,1"), None);
        assert_eq!(parse_rt_sr_res_shift("1"), None);
        assert_eq!(parse_rt_sr_res_shift("3,3,3"), None);
        assert_eq!(parse_rt_sr_res_shift("off"), None);
        assert_eq!(parse_tess_low("1"), Some(TessLowMode::BothLow));
        assert_eq!(parse_tess_low("low"), Some(TessLowMode::BothLow));
        assert_eq!(parse_tess_low("tess"), Some(TessLowMode::TessOnly));
        assert_eq!(parse_tess_low("tess-only"), Some(TessLowMode::TessOnly));
        assert_eq!(parse_tess_low("0"), None);
        assert_eq!(parse_rt_sr_steps("12"), Some(12));
        assert_eq!(parse_rt_sr_steps("low"), Some(12));
        assert_eq!(parse_rt_sr_steps("24"), None);
        assert_eq!(parse_rt_sr_steps("2"), None);
        assert_eq!(parse_rt_sr_dist("30"), Some(30.0));
        assert_eq!(parse_rt_sr_dist("50"), None);
        assert_eq!(parse_rt_sr_dist("5"), None);
        assert_eq!(parse_bvh_dyn_cap("192"), Some(192));
        assert_eq!(parse_bvh_dyn_cap("384"), None);
        assert_eq!(parse_bvh_dyn_cap("16"), None);
        assert_eq!(parse_rt_shadow_tier("auto"), Some((5, "auto (native dynamic)")));
        assert_eq!(parse_rt_shadow_tier("5"), Some((5, "auto (native dynamic)")));
        assert_eq!(parse_rt_shadow_tier("2"), Some((2, "tier 2")));
        assert_eq!(parse_rt_shadow_tier("4"), None);
        assert_eq!(parse_rt_shadow_cost("0.005"), Some(0.005));
        assert_eq!(parse_rt_shadow_cost("0.002"), None);
        assert_eq!(parse_rt_shadow_cost("0.5"), None);
        assert_eq!(parse_category_lod_scale("0.65"), Some(0.65));
        assert_eq!(parse_category_lod_scale("0.15"), Some(0.15));
        assert_eq!(parse_category_lod_scale("1.0"), None);
        assert_eq!(parse_category_lod_scale("0"), None);
        assert_eq!(parse_category_lod_scale("off"), None);
        assert_eq!(parse_category_lod_scale("0.05"), None);
        assert_eq!(scale_category_lod(1.0, 0.65), Some(0.65));
        assert_eq!(scale_category_lod(0.3, 0.65), Some(0.3 * 0.65));
        assert_eq!(scale_category_lod(0.2, 0.5), Some(G_LOD_SCALE_MIN));
        assert_eq!(scale_category_lod(0.1, 0.5), Some(0.1));
        assert_eq!(scale_category_lod(0.0, 0.65), None);
        assert_eq!(scale_category_lod(f32::NAN, 0.65), None);
        assert_eq!(parse_world_dist_scale("0.80"), Some([0.80, 0.80, 0.80]));
        assert_eq!(
            parse_world_dist_scale("0.85, 0.55, 0.45"),
            Some([0.85, 0.55, 0.45])
        );
        assert_eq!(
            parse_world_dist_scale("1.0,0.55,0.45"),
            Some([1.0, 0.55, 0.45])
        );
        assert_eq!(parse_world_dist_scale("1.0"), None);
        assert_eq!(parse_world_dist_scale("1.0,1.0,1.0"), None);
        assert_eq!(parse_world_dist_scale("0.85,0.55"), None);
        assert_eq!(parse_world_dist_scale("off"), None);
    }

    #[test]
    fn rt_and_bvh_patches_match_expected_layouts() {
        // g_SR_Active writer: `call +0x229b60; mov BYTE PTR [+0x876e1c0], al`.
        assert_eq!(
            target(STOCH_REFLECT_ACTIVE.at, STOCH_REFLECT_ACTIVE.bytes, 5),
            0x229b60
        );
        assert_eq!(
            target(STOCH_REFLECT_ACTIVE.at, STOCH_REFLECT_ACTIVE.bytes, 11),
            0x876e1c0
        );
        let sr = stoch_reflect_off_code();
        assert_eq!(sr.len(), STOCH_REFLECT_ACTIVE.bytes.len());
        assert_eq!(&sr[..5], &[0x31, 0xc0, 0x90, 0x90, 0x90]);
        assert_eq!(&sr[5..], &STOCH_REFLECT_ACTIVE.bytes[5..]);

        // Native RAGE 9 RTGI Primary & IrradianceCache probe budgets (default 256 -> budget).
        let half = rtgi_budget_code(128);
        assert_eq!(half, [128, 0, 0, 0, 128, 0, 0, 0]);
        assert_eq!(RTGI_PRIMARY_BUDGET.bytes, [0, 1, 0, 0, 0, 1, 0, 0]);
        assert_eq!(RTGI_IRRADIANCE_BUDGET.bytes, [0, 1, 0, 0, 0, 1, 0, 0]);

        // Master 4-tier RT preset table (+0x6b4d760, stride 0x100): T2 = T1 + 0x100.
        assert_eq!(RT_SP_RAYS_T2.at - RT_SP_RAYS_T1.at, 0x100);
        assert_eq!(RT_SP_SEC_T2.at - RT_SP_SEC_T1.at, 0x100);
        assert_eq!(RT_SR_RES_SHIFT_T2.at - RT_SR_RES_SHIFT_T1.at, 0x100);
        assert_eq!(
            rt_sr_res_shift_code([1, 2, 2]),
            [1, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0]
        );
        let tess_only = tess_low_code(TessLowMode::TessOnly);
        assert_eq!(tess_only.len(), TESS_DEEPSURF_CALL.bytes.len());
        assert_eq!(&tess_only[0..6], &[0xb9, 0x00, 0x00, 0x00, 0x00, 0x90]);
        assert_eq!(&tess_only[6..], &TESS_DEEPSURF_CALL.bytes[6..]);
        let tess_both = tess_low_code(TessLowMode::BothLow);
        assert_eq!(&tess_both[0..6], &[0xb9, 0x00, 0x00, 0x00, 0x00, 0x90]);
        assert_eq!(&tess_both[6..12], &[0xba, 0x00, 0x00, 0x00, 0x00, 0x90]);
        assert_eq!(&tess_both[12..], &TESS_DEEPSURF_CALL.bytes[12..]);
        assert_eq!(RT_SR_QUALITY_T2.at - RT_SR_QUALITY_T1.at, 0x100);
        assert_eq!(RT_SR_STEPS_T2.at - RT_SR_STEPS_T1.at, 0x100);
        assert_eq!(RT_SR_ROUGHNESS_T2.at - RT_SR_ROUGHNESS_T1.at, 0x100);
        assert_eq!(RT_SR_ROUGHNESS_T1.bytes.len(), RT_SR_ROUGHNESS_T0_BYTES.len());
        assert_eq!(RT_SR_ROUGHNESS_T2.bytes.len(), RT_SR_ROUGHNESS_T0_BYTES.len());
        assert_eq!(RT_SR_DIST_T2.at - RT_SR_DIST_T1.at, 0x100);
        assert_eq!(RT_WC_TIER_T2.at - RT_WC_TIER_T1.at, 0x100);
        assert_eq!(rt_sr_preset_dist_code(30.0).len(), RT_SR_DIST_T1.bytes.len());
        let max_d = rt_sr_max_dist_values(30.0);
        assert_eq!(max_d, [45.0, 90.0, 45.0, 45.0]);
        assert_eq!(rt_sr_max_dist_code(max_d).len(), RT_SR_MAX_DIST.bytes.len());

        // All four Set64BitMortonCodes IAT calls resolve to +0x6793fa8.
        const MORTON_IAT: usize = 0x6793fa8;
        for site in [&BVH_MORTON_1, &BVH_MORTON_2, &BVH_MORTON_3, &BVH_MORTON_4] {
            assert_eq!(target(site.at, site.bytes, site.bytes.len()), MORTON_IAT);
            let patched = bvh_morton32_code(site);
            assert_eq!(patched.len(), site.bytes.len());
            assert_eq!(&patched[..2], &[0xb2, 0x00]);
            assert_eq!(&patched[2..], &site.bytes[2..]);
        }

        // BVH Tier-0 fallthrough, dynamic skinned entity cap, and RT Shadow tier/cost patches.
        assert_eq!(bvh_tier0_code(), vec![0x90; 9]);
        for site in [&BVH_DYN_CAP_1, &BVH_DYN_CAP_2, &BVH_DYN_CAP_3] {
            let cap_code = bvh_dyn_cap_code(site, 192);
            assert_eq!(cap_code.len(), site.bytes.len());
            assert_eq!(&cap_code[..cap_code.len() - 4], &site.bytes[..site.bytes.len() - 4]);
            assert_eq!(&cap_code[cap_code.len() - 4..], &192u32.to_le_bytes());
        }
        let shadow_auto = rt_shadow_tier_code(5);
        assert_eq!(shadow_auto.len(), RT_SHADOW_TIER.bytes.len());
        assert_eq!(&shadow_auto[..6], &RT_SHADOW_TIER.bytes[..6]);
        assert_eq!(&shadow_auto[6..10], &5u32.to_le_bytes());

        let shadow_cost = rt_shadow_cost_code(0.005);
        assert_eq!(shadow_cost.len(), RT_SHADOW_COST.bytes.len());
        assert_eq!(&shadow_cost[..7], &[0xc7, 0x84, 0x24, 0x9c, 0x01, 0x00, 0x00]);
        assert_eq!(&shadow_cost[7..11], &0.005f32.to_bits().to_le_bytes());
        assert!(shadow_cost[11..].iter().all(|&b| b == 0x90));

        let fast_trace = bvh_flags_code(4);
        assert_eq!(fast_trace.len(), BVH_FLAGS_TABLE.bytes.len());
        assert_eq!(
            fast_trace,
            [4, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0]
        );
        let fast_build = bvh_flags_code(8);
        assert_eq!(
            fast_build,
            [8, 0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0]
        );

        // Verify all 5 secondary pass SMALL_CULL_GLOBAL reads and their 13-byte replacements.
        for (site, expected_modrm) in [
            (&SECONDARY_SMALL_CULL_1, 0x47u8),
            (&SECONDARY_SMALL_CULL_2, 0x47u8),
            (&SECONDARY_SMALL_CULL_3, 0x46u8),
            (&SECONDARY_SMALL_CULL_4, 0x46u8),
            (&SECONDARY_SMALL_CULL_5, 0x46u8),
        ] {
            assert_eq!(target(site.at, site.bytes, 8), SMALL_CULL_GLOBAL);
            assert_eq!(site.bytes[11], expected_modrm);
            let patched = secondary_small_cull_code(site, 6.0);
            assert_eq!(patched.len(), site.bytes.len());
            assert_eq!(&patched[..3], &[0xc7, expected_modrm, 0x20]);
            assert_eq!(&patched[3..7], &6.0f32.to_bits().to_le_bytes());
            assert!(patched[7..].iter().all(|&b| b == 0x90));
        }

        // Verify g_LodScale_Init_Platform call target (+0x5efeee0) and slot layout.
        assert_eq!(
            target(
                G_LOD_SCALE_INIT_CALL.at,
                G_LOD_SCALE_INIT_CALL.bytes,
                G_LOD_SCALE_INIT_CALL.bytes.len()
            ),
            0x5efeee0
        );
        assert!(G_LOD_SCALE_NON_GLOBAL_SLOTS.iter().all(|&s| s < 32));
        assert!(G_LOD_SCALE_NON_GLOBAL_SLOTS
            .windows(2)
            .all(|w| w[0] < w[1]));
        for global_slot in [0, 1, 10, 11, 12, 13, 14, 15, 16, 17] {
            assert!(!G_LOD_SCALE_NON_GLOBAL_SLOTS.contains(&global_slot));
        }

        // Verify 3-tier WORLD_LOD_DIST_SCALE exact 65-byte AVX encoding & RIP target.
        let wd = world_dist_scale_code([0.85, 0.55, 0.45]);
        assert_eq!(wd.len(), WORLD_LOD_DIST_SCALE.bytes.len());
        assert_eq!(target(WORLD_LOD_DIST_SCALE.at, &wd, 39), WORLD_LOD_TABLE_RVA);
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(wd[7..11].try_into().unwrap())),
            0.85 * 0.85
        );
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(wd[11..15].try_into().unwrap())),
            0.55 * 0.55
        );
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(wd[21..25].try_into().unwrap())),
            0.45 * 0.45
        );

        // Verify no RT/BVH sites overlap each other or ApplySettings sites.
        let sites = [
            &LOD_SCALE,
            &SMALL_CULL,
            &SECONDARY_SMALL_CULL_1,
            &SECONDARY_SMALL_CULL_2,
            &SECONDARY_SMALL_CULL_3,
            &SECONDARY_SMALL_CULL_4,
            &SECONDARY_SMALL_CULL_5,
            &G_LOD_SCALE_INIT_CALL,
            &VEHICLE_LOD_BIAS,
            &SUBSYSTEM_ITER_TIER,
            &STOCH_REFLECT_ACTIVE,
            &STOCH_REFLECT_QUALITY,
            &RT_SP_RAYS_T1,
            &RT_SP_RAYS_T2,
            &RT_SP_SEC_T1,
            &RT_SP_SEC_T2,
            &RT_SR_RES_SHIFT_T1,
            &RT_SR_RES_SHIFT_T2,
            &RT_SR_QUALITY_T1,
            &RT_SR_QUALITY_T2,
            &RT_SR_STEPS_T1,
            &RT_SR_STEPS_T2,
            &RT_SR_ROUGHNESS_T1,
            &RT_SR_ROUGHNESS_T2,
            &RT_SR_DIST_T1,
            &RT_SR_DIST_T2,
            &RT_SR_MAX_DIST,
            &RT_WC_TIER_T1,
            &RT_WC_TIER_T2,
            &RTGI_PRIMARY_BUDGET,
            &RTGI_IRRADIANCE_BUDGET,
            &BVH_MORTON_1,
            &BVH_MORTON_2,
            &BVH_MORTON_3,
            &BVH_MORTON_4,
            &BVH_TIER_CONFIG,
            &BVH_DYN_CAP_1,
            &BVH_DYN_CAP_2,
            &BVH_DYN_CAP_3,
            &RT_SHADOW_TIER,
            &RT_SHADOW_COST,
            &BVH_FLAGS_TABLE,
        ];
        for (i, a) in sites.iter().enumerate() {
            for b in &sites[i + 1..] {
                assert!(
                    a.at + a.bytes.len() <= b.at || b.at + b.bytes.len() <= a.at,
                    "{} overlaps {}",
                    a.what,
                    b.what
                );
            }
        }
    }
}
