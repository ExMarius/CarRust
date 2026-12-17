//! Narrow integration boundary. Deliberately SDK-neutral until the f1bb66f SDK is restored.
//! Replace each TODO with the matching `mod_api` hook/host call; don't call game internals directly.
use crate::runtime::{Rig,Vehicle,Controls,Surface,TickResult};

#[derive(Clone,Copy,Debug,Default)] pub struct DisplayIds(pub [u64;6]);

/// TODO(SDK f1bb66f): implement with the typed item-use-on hook and read held item + hit position.
pub fn use_item_on(_item_id:&str,_position:[f32;3],_facing:[f32;3])->bool { false }
/// TODO(SDK f1bb66f): spawn six item_display entities using the supported entity/item-display Part/API.
pub fn spawn_item_display(_mesh_ids:[&str;6],_transforms:[crate::runtime::Transform;6])->Option<DisplayIds>{None}
/// TODO(SDK f1bb66f): update transforms only for changed display IDs; map interpolation duration safely.
pub fn update_transform(_ids:DisplayIds,_result:&TickResult,_interpolation_ticks:u8){}
/// TODO(SDK f1bb66f): remove all six spawned entities on despawn, unload, and mod shutdown.
pub fn remove_entity(_ids:DisplayIds){}
/// TODO(SDK f1bb66f): register the correct 20-TPS server tick hook; bridge inputs and world surface friction.
pub fn tick(_vehicle:&mut Vehicle,_rig:&Rig,_controls:Controls,_surface:Surface,_dt:f32,_nearest_player:f32)->TickResult { _vehicle.tick(_controls,_surface,_rig,_dt,_nearest_player) }
