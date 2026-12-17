pub mod horizon_bridge;
pub mod runtime;

use mod_api::{ItemKey, ServerHost};
use runtime::{Controls, Rig, Surface, TickResult, V3, Vehicle};
use std::sync::OnceLock;

static RIG: OnceLock<Rig> = OnceLock::new();
fn rig() -> &'static Rig {
    RIG.get_or_init(|| {
        Rig::from_json(include_str!("../data/carrust/rig/elegy_rig.json"))
            .expect("committed CarRust rig must parse")
    })
}

#[derive(Debug)]
pub struct ActiveVehicle {
    pub displays: horizon_bridge::DisplaySet,
    pub simulation: Vehicle,
    pub dimension: String,
}

/// Server hook adapter calls this after validating the clicked item and target block.
/// It creates one body, four wheel and one steering item display.
pub fn place_vehicle(
    host: &mut dyn ServerHost,
    dimension: &str,
    position: [f32; 3],
    yaw: f32,
    body: ItemKey,
    wheel: ItemKey,
    steering: ItemKey,
) -> Result<ActiveVehicle, horizon_bridge::BridgeError> {
    let mut simulation = Vehicle::default();
    simulation.position = V3 {
        x: position[0],
        y: position[1],
        z: position[2],
    };
    simulation.yaw = yaw;
    let transforms = simulation
        .tick(Controls::default(), Surface::default(), rig(), 0.0, 0.0)
        .transforms;
    let items = horizon_bridge::display_item_keys(body, wheel, steering);
    let displays = horizon_bridge::spawn_item_displays(host, dimension, items, transforms)?;
    Ok(ActiveVehicle {
        displays,
        simulation,
        dimension: dimension.to_owned(),
    })
}

/// Called from the authoritative server tick; the bridge emits display updates only when dirty.
pub fn tick_vehicle(
    host: &mut dyn ServerHost,
    vehicle: &mut ActiveVehicle,
    controls: Controls,
    surface: Surface,
    nearest_player: f32,
) -> TickResult {
    let result = horizon_bridge::tick(
        &mut vehicle.simulation,
        rig(),
        controls,
        surface,
        nearest_player,
    );
    if result.dirty {
        let _ = horizon_bridge::update_transform(host, vehicle.displays, &result);
    }
    result
}

pub fn remove_vehicle(host: &mut dyn ServerHost, vehicle: &ActiveVehicle) -> bool {
    horizon_bridge::remove_entity(host, vehicle.displays)
}

#[derive(Default)]
struct CarRust;

#[mod_api::horizon_mod]
impl mod_api::Hooks for CarRust {}
