//! This fork's own number for what its translator makes.
//!
//! `TRANSLATOR_VERSION` in `lib.rs` is upstream's line and is kept as
//! upstream has it: a pick that changes it brings upstream's number, and the
//! line is never edited here, so it does not conflict. This fork's
//! translator at upstream's number is not upstream's translator at that
//! number (the records' copy, picks left out or taken ahead), so the key of
//! every cached translation (`victory-gpu`'s `shader_cache`) holds this
//! number too.
//!
//! **Bump it with any change of this fork that changes the translation of a
//! shader** (its DXIL or what the host binds for it), and with every pick
//! from upstream that does, whether or not the pick moves upstream's line.
//! Changes that do not (speed, diagnostics, tests, shaders that did not
//! translate before, a switch that is named in the key when set) leave it.
//! `victory shaders` translates again what an earlier build cached and says
//! how many came out different: if any did, the bump was due.
//!
//! 1: upstream's 11 to 20 on this fork's records' copy; the early depth test
//! wherever the title asks (b97c80a); the fused multiply-add marked
//! `dx.precise`.
//! 2: `VICTORY_RECORD_PLACES=1` and `VICTORY_RECORD_RANGES=1` on by default
//! (set `=0` to disable), 16-byte record / 8-byte carried-places and directory
//! load alignment with preserved 32-byte alignment across `records_copied`, and
//! dominator-LCA (outside natural loops) placement for fixed-table descriptor
//! handles instead of unconditional entry-block hoisting.
pub const FORK_TRANSLATOR_REVISION: u32 = 2;
