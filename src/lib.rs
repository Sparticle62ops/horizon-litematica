//! litematica runtime for Horizon (phase 1): the schematic data model and the
//! .litematic (NBT) reader/writer, ported from maruohon/litematica (LGPL-3.0).
//! Format details verified against litemapy (SmylerMC/litemapy), the reference
//! implementation of the format.
//!
//! The world-glue layer (the ghost overlay drawn into the world, the printer
//! that walks placements into real block changes, and the command surface that
//! reads the world for verify/savearea) waits on Horizon's world-render and
//! world-read mod API surfaces; see the gap sections in `horizon-mod.toml`.

pub mod commands;
pub mod litematic;
pub mod materials;
pub mod nbt;
pub mod overlay;
pub mod placements;
pub mod printer;
pub mod verify;

pub use commands::{
    air_ghosts, clipboard_report, clipboard_snapshot, clipboard_store, last_schematic,
    load_schematic_file, materials_report, parse_command, paste_ghosts, save_loaded_schematic,
    selection_box, selection_report, selection_set, Command, SelectSub,
};
pub use litematic::{
    gzip_stored, gunzip, nbits_for_palette, parse_state_key, schematic_from_states, BlockState,
    Metadata, Region, Schematic,
};
pub use materials::{material_list, total_blocks, MaterialLine};
pub use overlay::{color_for, overlay_for, GhostBlock, OverlayKind};
pub use placements::{transform, Placement};
pub use printer::{needs_place, pending_steps, print_order, print_order_ghosts, PrintStep};
pub use verify::{verify, Mismatch, MismatchKind};

/// The mod. No settings yet: the schematic model layer carries upstream
/// behavior, the config surface lands with the world glue it drives.
#[derive(Default)]
pub struct Litematica;

#[mod_api::horizon_mod]
impl mod_api::Hooks for Litematica {
    fn register(&self, _r: &mut dyn mod_api::Registrar, _cx: &mod_api::RegistrationContext) {}
}
