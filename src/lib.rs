pub mod horizon_bridge;
pub mod runtime;

use mod_api::{
    self, Hand, HostSide, Identifier, InteractionResult, ItemKey, ItemPart, Registrar,
    RegistrationContext, ServerHost, UseOnEvent,
};
use runtime::{Controls, Rig, Surface, TickResult, V3, Vehicle};
use std::sync::{Arc, Mutex, OnceLock};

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
struct CarRust {
    vehicles: Arc<Mutex<Vec<ActiveVehicle>>>,
}

#[derive(Clone)]
struct VehicleItem(Arc<Mutex<Vec<ActiveVehicle>>>);

#[mod_api::horizon_part]
impl ItemPart for VehicleItem {
    fn use_on(&self, side: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else { return None; };
        let player = host.players().acting_player()?;
        let level = host.entity_level(player.entity())?;
        let dimension = host.dimension_key_id(level.dimension())?;
        let yaw = host.entity_rotation(player.entity()).map(|r| r[0].to_radians()).unwrap_or(0.0);
        let [x, y, z] = event.pos;
        let body = resolve_item(host, "carrust:elegy_body")?;
        let wheel = resolve_item(host, "carrust:elegy_wheel")?;
        let steering = resolve_item(host, "carrust:elegy_steering")?;
        let placed = place_vehicle(
            host,
            &dimension,
            [x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5],
            yaw,
            body,
            wheel,
            steering,
        ).ok()?;
        if host.player_is_creative(player) != Some(true) {
            let slot = if event.hand == Hand::Off {
                40
            } else {
                host.player_selected_slot(player)? as u32
            };
            let held = host.player_inventory_slots(player)?
                .into_iter()
                .find(|(number, stack)| *number == slot && stack.item() == event.stack.item())
                .map(|(_, stack)| stack)?;
            let replacement = if held.count() == 1 {
                None
            } else {
                let mut rest = held;
                rest.set_count(rest.count() - 1).ok()?;
                Some(rest)
            };
            if host.player_set_inventory_slot(player, slot, replacement).is_err() {
                let _ = remove_vehicle(host, &placed);
                return None;
            }
        }
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(placed);
        Some(InteractionResult::SuccessServer)
    }
}

fn resolve_item(host: &dyn ServerHost, id: &str) -> Option<ItemKey> {
    let id = Identifier::parse(id).ok()?;
    host.item_key(&id)
}

#[mod_api::horizon_mod]
impl mod_api::Hooks for CarRust {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let item = registrar.item_key("carrust:elegy_rh8");
        registrar.item_part(item, VehicleItem(Arc::clone(&self.vehicles)));
    }
}
