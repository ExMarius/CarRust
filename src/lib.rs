pub mod horizon_bridge;
pub mod runtime;

use mod_api::{
    self, Hand, HostSide, Identifier, InteractionResult, ItemKey, ItemPart, Registrar,
    RegistrationContext, ServerHost, UseOnEvent,
};
use runtime::{Controls, Rig, Surface, TickResult, V3, Vehicle};
use std::{collections::HashMap, sync::{Arc, Mutex, OnceLock, atomic::{AtomicI32, Ordering}}};

static RIG: OnceLock<Rig> = OnceLock::new();
// Local movement_input feeds the integrated server; remote players arrive through player_input.
static LOCAL_INPUT_FLAGS: AtomicI32 = AtomicI32::new(0);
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
    driver: Option<(u128, u32)>,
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
        driver: None,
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
    inputs: Arc<Mutex<HashMap<u128, i32>>>,
}

#[derive(Clone)]
struct VehicleItem(Arc<Mutex<Vec<ActiveVehicle>>>, Arc<Mutex<HashMap<u128, i32>>>);

#[mod_api::horizon_part]
impl ItemPart for VehicleItem {
    fn use_on(&self, side: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else { return None; };
        let player = host.players().acting_player()?;
        let level = player.level(host)?;
        let dimension = level.dimension().id(host)?;
        let yaw = player.entity().rotation(host).map(|r| r[0].to_radians()).unwrap_or(0.0);
        let [x, y, z] = event.pos;
        let body = resolve_item(host, "carrust:elegy_body")?;
        let wheel = resolve_item(host, "carrust:elegy_wheel")?;
        let steering = resolve_item(host, "carrust:elegy_steering")?;
        let consume = if player.is_creative(host) == Some(true) {
            None
        } else {
            let slot = if event.hand == Hand::Off { 40 } else { player.selected_slot(host)? as u32 };
            let held = player.inventory_slots(host)?.into_iter()
                .find(|(number, stack)| *number == slot && stack.item() == event.stack.item())
                .map(|(_, stack)| stack)?;
            let replacement = if held.count() == 1 { None } else {
                let mut rest = held;
                rest.set_count(rest.count() - 1).ok()?;
                Some(rest)
            };
            Some((slot, replacement))
        };
        let placed = place_vehicle(
            host,
            &dimension,
            [x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5],
            yaw,
            body,
            wheel,
            steering,
        ).ok()?;
        if let Some((slot, replacement)) = consume {
            if player.set_inventory_slot(host, slot, replacement).is_err() {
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
        registrar.item_part(item, VehicleItem(Arc::clone(&self.vehicles), Arc::clone(&self.inputs)));
    }

    fn entity_interact(&self, side: HostSide<'_>, event: &mut mod_api::EntityInteractEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else { return None; };
        let interacted = u32::try_from(event.entity).ok()?;
        let index = {
            let vehicles = self.vehicles.lock().unwrap_or_else(|e| e.into_inner());
            vehicles.iter().position(|v| v.displays.ids.contains(&interacted))?
        };
        let player = host.players().acting_player()?;
        if event.stack.is_some_and(|stack| resolve_item(host, "carrust:wrench").is_some_and(|wrench| stack.item() == wrench)) {
            let mut vehicles = self.vehicles.lock().unwrap_or_else(|e| e.into_inner());
            let vehicle = vehicles.remove(index);
            let car = resolve_item(host, "carrust:elegy_rh8")?;
            let stack = mod_api::ItemStack::of(car);
            let occupied = player.inventory_slots(host)?;
            if let Some(slot) = (0..36).find(|slot| !occupied.iter().any(|(used, _)| used == slot)) {
                let _ = player.set_inventory_slot(host, slot, Some(stack));
            } else {
                let _ = player.entity().spawn_at_location(host, stack, 0.0);
            }
            if let Some((_, driver_id)) = vehicle.driver {
                if let Some(driver) = host.entity(driver_id) { let _ = driver.stop_riding(host); }
            }
            let _ = remove_vehicle(host, &vehicle);
            return Some(InteractionResult::SuccessServer);
        }
        if event.stack.is_some() { return None; }
        let seat_id = self.vehicles.lock().unwrap_or_else(|e| e.into_inner())[index].displays.ids[0];
        let seat = host.entity(seat_id)?;
        if !player.entity().start_riding(host, seat, false) { return None; }
        self.vehicles.lock().unwrap_or_else(|e| e.into_inner())[index].driver = Some((player.uuid(), player.entity().id()));
        Some(InteractionResult::SuccessServer)
    }

    fn movement_input(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::MovementInputEvent) {
        let mut flags = 0;
        if event.forward_key || event.forward > 0.0 { flags |= 1; }
        if event.backward_key || event.forward < 0.0 { flags |= 2; }
        if event.left_key || event.strafe > 0.0 { flags |= 4; }
        if event.right_key || event.strafe < 0.0 { flags |= 8; }
        if event.jump { flags |= 16; }
        if event.sneak { flags |= 32; }
        if event.sprint { flags |= 64; }
        LOCAL_INPUT_FLAGS.store(flags, Ordering::Relaxed);
    }

    fn player_input(&self, _: &mut dyn ServerHost, event: &mut mod_api::PlayerInputEvent<'_>) {
        self.inputs.lock().unwrap_or_else(|e| e.into_inner()).insert(event.player, event.flags);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut mod_api::ServerTickEvent<'_>) {
        if !matches!(event.phase, mod_api::ServerTickPhase::ServerTickStart { world_running: true }) { return; }
        let mut vehicles = self.vehicles.lock().unwrap_or_else(|e| e.into_inner());
        for vehicle in vehicles.iter_mut() {
            let Some((uuid, entity_id)) = vehicle.driver else { continue; };
            let flags = self.inputs.lock().unwrap_or_else(|e| e.into_inner()).get(&uuid).copied()
                .unwrap_or_else(|| LOCAL_INPUT_FLAGS.load(Ordering::Relaxed));
            if flags & 32 != 0 {
                if let Some(driver) = host.entity(entity_id) { let _ = driver.stop_riding(host); }
                vehicle.driver = None;
                continue;
            }
            let controls = Controls::from_keys(flags & 1 != 0, flags & 4 != 0, flags & 2 != 0, flags & 8 != 0, flags & 16 != 0, false);
            let _ = tick_vehicle(host, vehicle, controls, Surface::default(), 16.0);
            if let Some(driver) = host.entity(entity_id) {
                let p = vehicle.simulation.position;
                let _ = driver.teleport_to(host, [f64::from(p.x), f64::from(p.y + 0.82), f64::from(p.z)], Some([vehicle.simulation.yaw.to_degrees(), 0.0]));
            }
        }
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, _: &mut mod_api::ServerStoppingEvent) {
        let mut vehicles = self.vehicles.lock().unwrap_or_else(|e| e.into_inner());
        for vehicle in vehicles.drain(..) { let _ = remove_vehicle(host, &vehicle); }
        self.inputs.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
