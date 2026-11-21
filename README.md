# Litematica for Horizon

Exact 1:1 Rust port of [Litematica](https://github.com/maruohon/litematica)
(upstream licence LGPL-3.0-only, carried; upstream copyright maruohon) for the
Horizon client, by sparticle.

Phase 1 ships the schematic data model on the pinned mod API:

- The `.litematic` container: Metadata + Regions, read and write, format
  verified against litemapy (SmylerMC/litemapy), the reference implementation.
- The bit-packed `BlockStates` array: palette rule
  `max(ceil(log2(palette_len)), 2)`, continuous LSB-first packing across i64
  words, block indices y-major (x fastest, then z, then y).
- A dependency-free gzip codec (stored-block writer plus a full inflate
  reader), CRC-32 verified, reading real deflate streams.
- Placements (turns and mirrors), the ghost overlay for previews,
  verification against a placed region, the print order, materials lists.
- The `/litematica` command surface: load, save, savearea, verify, clipboard
  (copy, list, paste, cut), build, selection boxes, status, clear.

Hardening, beyond the upstream behaviour, for Horizon's command-clickable
chat environment: `/litematica save` and `/litematica load` resolve file
names through `sandbox_path`, which keeps every schematic file inside the
mod's own `./schematics/` folder (absolute paths, separators, `..` and
leading-dot names are refused); the NBT reader caps every array and list
length by the bytes actually left in the file and limits nesting to 512
deep; loading caps region volume at 8,388,608 blocks (the same cap saves
use) with checked size arithmetic; palette and packed-array lookups are
bounds-checked with an air fallback; derived metadata is saturating.

The world-glue layer (drawing the overlay into the world render, walking
placements into real block changes, and the world reads behind
verify/savearea/clipboard) waits on Horizon's world-render and world-read
mod API surfaces; see the gap sections in `horizon-mod.toml` and the
`mod API:` issues on horizon-rust/horizon.

Pinned to Horizon f00125f61f794aaa3d4e950d301f353b35b6ee3d, horizon-mixins
e59da9094f0c2fdda6c627fe9eff22dec6a906f0 and mod API 0.2.

Licence: LGPL-3.0-only (upstream, carried). Upstream:
https://github.com/maruohon/litematica.
