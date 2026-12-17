//! Concrete server-side display operations for the f1bb66f `horizon-mod-api` surface.
//! The caller owns vehicle/input state; this module owns entity creation, display configuration,
//! interpolation, transforms, and deterministic teardown.
use mod_api::{
    Compound, DisplayRef, EntityRef, ItemKey, ItemStack, RemovalReason, ServerHost,
    Transformation,
};

use crate::runtime::{Controls, Rig, Surface, TickResult, Transform, Vehicle};

pub const PART_COUNT: usize = 6;
pub const INTERPOLATION_TICKS: i32 = 3;
const DISPLAY_KIND: &str = "minecraft:item_display";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeError {
    SummonRefused,
    EntityUnavailable,
    NotDisplay,
    ItemRejected,
    TransformRejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplaySet {
    pub ids: [u32; PART_COUNT],
}

/// The desired display item keys, in rig order: body, front-left, front-right,
/// rear-left, rear-right, steering wheel. Resolve these keys once at registration/load.
pub fn display_item_keys(body: ItemKey, wheel: ItemKey, steering: ItemKey) -> [ItemKey; PART_COUNT] {
    [body, wheel, wheel, wheel, wheel, steering]
}

/// Spawn and fully initialize the six `item_display`s. Partial spawns are removed on error.
pub fn spawn_item_displays(
    host: &mut dyn ServerHost,
    dimension: &str,
    item_keys: [ItemKey; PART_COUNT],
    initial: [Transform; PART_COUNT],
) -> Result<DisplaySet, BridgeError> {
    let mut ids = [u32::MAX; PART_COUNT];
    for i in 0..PART_COUNT {
        let p = initial[i].position;
        let Some(id) = host.summon(
            dimension,
            DISPLAY_KIND,
            [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
            Compound::default(),
        ) else {
            remove_partial(host, &ids);
            return Err(BridgeError::SummonRefused);
        };
        ids[i] = id;
        let Some(entity) = host.entity(id) else {
            remove_partial(host, &ids);
            return Err(BridgeError::EntityUnavailable);
        };
        let Some(display) = host.display(entity) else {
            remove_partial(host, &ids);
            return Err(BridgeError::NotDisplay);
        };
        if let Err(error) = configure_display(host, display, item_keys[i]) {
            remove_partial(host, &ids);
            return Err(error);
        }
        if !set_transform(host, entity, display, initial[i], false) {
            remove_partial(host, &ids);
            return Err(BridgeError::TransformRejected);
        }
    }
    Ok(DisplaySet { ids })
}

fn configure_display(host: &mut dyn ServerHost, display: DisplayRef, key: ItemKey) -> Result<(), BridgeError> {
    match host.display_set_item(display, Some(ItemStack::of(key))) {
        Ok(true) => {}
        _ => return Err(BridgeError::ItemRejected),
    }
    let _ = host.display_set_view_range(display, 48.0);
    let _ = host.display_set_shadow_radius(display, 0.0);
    let _ = host.display_set_interpolation_duration(display, INTERPOLATION_TICKS);
    let _ = host.display_set_teleport_duration(display, INTERPOLATION_TICKS);
    Ok(())
}

fn transformation(transform: Transform) -> Transformation {
    Transformation {
        translation: [0.0; 3],
        left_rotation: [
            transform.rotation.x,
            transform.rotation.y,
            transform.rotation.z,
            transform.rotation.w,
        ],
        scale: [1.0; 3],
        right_rotation: [0.0, 0.0, 0.0, 1.0],
    }
}

fn set_transform(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    display: DisplayRef,
    transform: Transform,
    interpolate: bool,
) -> bool {
    let p = transform.position;
    if !host.entity_teleport_to(entity, [f64::from(p.x), f64::from(p.y), f64::from(p.z)], None) {
        return false;
    }
    if !host.display_set_transformation(display, transformation(transform)) {
        return false;
    }
    if interpolate {
        let _ = host.display_set_start_interpolation(display, 0);
    }
    true
}

/// Apply transforms only when the pure runtime reports `dirty`.
/// Every entity receives its position and quaternion, with 3-tick client easing.
pub fn update_transform(host: &mut dyn ServerHost, ids: DisplaySet, result: &TickResult) -> bool {
    if !result.dirty {
        return false;
    }
    let mut all_ok = true;
    for i in 0..PART_COUNT {
        let Some(entity) = host.entity(ids.ids[i]) else { all_ok = false; continue; };
        let Some(display) = host.display(entity) else { all_ok = false; continue; };
        all_ok &= set_transform(host, entity, display, result.transforms[i], true);
    }
    all_ok
}

/// Remove each surviving part; stale IDs are harmless and do not prevent cleanup of the rest.
pub fn remove_entity(host: &mut dyn ServerHost, ids: DisplaySet) -> bool {
    let mut all_removed = true;
    for id in ids.ids {
        if let Some(entity) = host.entity(id) {
            all_removed &= host.entity_remove(entity, RemovalReason::Discarded);
        }
    }
    all_removed
}

fn remove_partial(host: &mut dyn ServerHost, ids: &[u32; PART_COUNT]) {
    for id in ids.iter().copied().filter(|id| *id != u32::MAX) {
        if let Some(entity) = host.entity(id) {
            let _ = host.entity_remove(entity, RemovalReason::Discarded);
        }
    }
}

/// The authoritative 20-TPS callback uses the allocation-free simulation core.
pub fn tick(
    vehicle: &mut Vehicle,
    rig: &Rig,
    controls: Controls,
    surface: Surface,
    nearest_player: f32,
) -> TickResult {
    vehicle.tick(controls, surface, rig, 0.05, nearest_player)
}
