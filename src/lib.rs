pub mod horizon_bridge;
pub mod runtime;

use mod_api::{
    self, Hand, HostBlockStates, HostSide, Identifier, InteractionResult, ItemKey, ItemPart, Registrar,
    RegistrationContext, ServerHost, UseOnEvent,
};
use runtime::{Controls, Rig, Surface, TickResult, V3, Vehicle};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicI32, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
};

static RIG: OnceLock<Rig> = OnceLock::new();
// Integrated-server fallback; remote clients deliver the same vanilla PlayerInput flags to player_input.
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
    simulation.position = V3 { x: position[0], y: position[1], z: position[2] };
    simulation.yaw = yaw;
    let transforms = simulation
        .tick(Controls::default(), Surface::default(), rig(), 0.0, 0.0)
        .transforms;
    let items = horizon_bridge::display_item_keys(body, wheel, steering);
    let displays = horizon_bridge::spawn_item_displays(host, dimension, items, transforms)?;
    Ok(ActiveVehicle { displays, simulation, dimension: dimension.to_owned(), driver: None })
}

pub fn tick_vehicle(
    host: &mut dyn ServerHost,
    vehicle: &mut ActiveVehicle,
    controls: Controls,
    surface: Surface,
    nearest_player: f32,
) -> TickResult {
    let result = horizon_bridge::tick(&mut vehicle.simulation, rig(), controls, surface, nearest_player);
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
    ticks: AtomicU64,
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
        let placed = place_vehicle(host, &dimension, [x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5], yaw, body, wheel, steering).ok()?;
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
    host.item_key(&Identifier::parse(id).ok()?)
}

/// Probe collision tops only below the four tire patches. The bounded vertical query allows
/// smooth slab/stair and one-block step following without loading chunks.
fn sample_surface(host: &dyn ServerHost, vehicle: &ActiveVehicle) -> Surface {
    let Some(level) = host.level(&vehicle.dimension) else { return Surface::default(); };
    let yaw = runtime::Q::axis(V3 { x: 0.0, y: 1.0, z: 0.0 }, vehicle.simulation.yaw);
    let mut contacts = [None; 4];
    let mut friction = 0.6_f32;
    for wheel in 0..4 {
        let offset = yaw.rotate(rig().offsets[wheel + 1]);
        let x = vehicle.simulation.position.x + offset.x;
        let z = vehicle.simulation.position.z + offset.z;
        let y = vehicle.simulation.position.y;
        let bounds = [f64::from(x - 0.18), f64::from(y - 1.2), f64::from(z - 0.18),
                      f64::from(x + 0.18), f64::from(y + 1.05), f64::from(z + 0.18)];
        let Some(boxes) = level.collision_boxes(host, bounds) else { continue; };
        contacts[wheel] = boxes.iter()
            .filter(|b| b[3] > f64::from(x - 0.18) && b[0] < f64::from(x + 0.18)
                     && b[5] > f64::from(z - 0.18) && b[2] < f64::from(z + 0.18)
                     && b[4] >= f64::from(y - 1.2) && b[4] <= f64::from(y + 1.05))
            .map(|b| b[4] as f32).max_by(f32::total_cmp);
        if let Some(top) = contacts[wheel] {
            if let Some(state) = level.block_state(host, [x.floor() as i32, (top - 0.001).floor() as i32, z.floor() as i32]) {
                friction = host.block_states().friction(state).unwrap_or(friction);
            }
        }
    }
    let (mut sum, mut count) = (0.0_f32, 0_u32);
    for height in contacts.iter().flatten() { sum += *height; count += 1; }
    let ground_y = (count > 0).then(|| sum / count as f32);
    let front = mean_pair(contacts[0], contacts[1]);
    let rear = mean_pair(contacts[2], contacts[3]);
    let left = mean_pair(contacts[0], contacts[2]);
    let right = mean_pair(contacts[1], contacts[3]);
    let pitch = match (front, rear) { (Some(f), Some(r)) => ((f-r) / rig().wheelbase).atan(), _ => 0.0 };
    let roll = match (left, right) { (Some(l), Some(r)) => -((l-r) / rig().track).atan(), _ => 0.0 };
    let grip = (0.6 / friction.max(0.05)).clamp(0.28, 1.25);
    Surface { grip, rolling_drag: 0.018 * grip, ground_y, pitch, roll }
}
fn mean_pair(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) { (Some(a), Some(b)) => Some((a+b)*0.5), (Some(a), None) | (None, Some(a)) => Some(a), _ => None }
}

fn safe_dismount_position(host: &dyn ServerHost, vehicle: &ActiveVehicle) -> Option<[f64; 3]> {
    let level = host.level(&vehicle.dimension)?;
    let car = vehicle.simulation.position;
    let yaw = runtime::Q::axis(V3 { x: 0.0, y: 1.0, z: 0.0 }, vehicle.simulation.yaw);
    for side in [-1.0_f32, 1.0] {
        let offset = yaw.rotate(V3 { x: 0.0, y: 0.0, z: side * 1.25 });
        let (x, z) = (car.x + offset.x, car.z + offset.z);
        let bounds = [f64::from(x - 0.32), f64::from(car.y - 1.5), f64::from(z - 0.32),
                      f64::from(x + 0.32), f64::from(car.y + 0.25), f64::from(z + 0.32)];
        let boxes = level.collision_boxes(host, bounds)?;
        let top = boxes.iter().filter(|b| b[3] > f64::from(x - 0.3) && b[0] < f64::from(x + 0.3)
                    && b[5] > f64::from(z - 0.3) && b[2] < f64::from(z + 0.3)
                    && b[4] <= f64::from(car.y + 0.12) && b[4] >= f64::from(car.y - 1.5))
            .map(|b| b[4]).max_by(f64::total_cmp)?;
        let clear = [f64::from(x - 0.3), top + 0.02, f64::from(z - 0.3),
                     f64::from(x + 0.3), top + 1.82, f64::from(z + 0.3)];
        if level.has_collisions(host, clear) == Some(false) {
            return Some([f64::from(x), top + 0.02, f64::from(z)]);
        }
    }
    None
}

#[mod_api::horizon_mod]
impl mod_api::Hooks for CarRust {
    fn items(&self, _: &RegistrationContext, event: &mut mod_api::ItemsEvent<'_>) {
        // Native mods must declare registry entries in code; horizon/item JSON supplies properties only.
        event.items.extend([
            mod_api::Item::new("carrust:elegy_rh8", "minecraft:iron_ingot"),
            mod_api::Item::new("carrust:elegy_body", "minecraft:iron_ingot"),
            mod_api::Item::new("carrust:elegy_wheel", "minecraft:iron_ingot"),
            mod_api::Item::new("carrust:elegy_steering", "minecraft:iron_ingot"),
        ]);
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let item = registrar.item_key("carrust:elegy_rh8");
        registrar.item_part(item, VehicleItem(Arc::clone(&self.vehicles), Arc::clone(&self.inputs)));
    }

    fn entity_interact(&self, side: HostSide<'_>, event: &mut mod_api::EntityInteractEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else { return None; };
        let interacted = u32::try_from(event.entity).ok()?;
        let index = self.vehicles.lock().unwrap_or_else(|e| e.into_inner())
            .iter().position(|v| v.displays.ids.contains(&interacted))?;
        let player = host.players().acting_player()?;
        if event.stack.is_some_and(|stack| resolve_item(host, "carrust:wrench").is_some_and(|wrench| stack.item() == wrench)) {
            let car = resolve_item(host, "carrust:elegy_rh8")?;
            let mut vehicles = self.vehicles.lock().unwrap_or_else(|e| e.into_inner());
            let vehicle = vehicles.remove(index);
            if let Some((_, driver_id)) = vehicle.driver {
                if let Some(driver) = host.entity(driver_id) { let _ = driver.stop_riding(host); }
            }
            let stack = mod_api::ItemStack::of(car);
            if let Some(occupied) = player.inventory_slots(host) {
                if let Some(slot) = (0..36).find(|slot| !occupied.iter().any(|(used, _)| used == slot)) {
                    let _ = player.set_inventory_slot(host, slot, Some(stack));
                } else { let _ = player.entity().spawn_at_location(host, stack, 0.0); }
            } else { let _ = player.entity().spawn_at_location(host, stack, 0.0); }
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
        let tick = self.ticks.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let mut vehicles = self.vehicles.lock().unwrap_or_else(|e| e.into_inner());
        let mut index = 0;
        while index < vehicles.len() {
            if vehicles[index].displays.ids.iter().any(|id| host.entity(*id).is_none()) {
                let orphaned = vehicles.remove(index);
                if let Some((_, driver_id)) = orphaned.driver {
                    if let Some(driver) = host.entity(driver_id) { let _ = driver.stop_riding(host); }
                }
                let _ = remove_vehicle(host, &orphaned);
                continue;
            }
            let Some((uuid, entity_id)) = vehicles[index].driver else { index += 1; continue; };
            let flags = self.inputs.lock().unwrap_or_else(|e| e.into_inner()).get(&uuid).copied()
                .unwrap_or_else(|| LOCAL_INPUT_FLAGS.load(Ordering::Relaxed));
            if flags & 32 != 0 {
                if let Some(driver) = host.entity(entity_id) {
                    let _ = driver.stop_riding(host);
                    if let Some(pos) = safe_dismount_position(host, &vehicles[index]) { let _ = driver.teleport_to(host, pos, None); }
                }
                vehicles[index].driver = None;
                self.inputs.lock().unwrap_or_else(|e| e.into_inner()).remove(&uuid);
                index += 1;
                continue;
            }
            let controls = Controls::from_keys(flags & 1 != 0, flags & 4 != 0, flags & 2 != 0, flags & 8 != 0, flags & 16 != 0, false);
            let surface = sample_surface(host, &vehicles[index]);
            let _ = tick_vehicle(host, &mut vehicles[index], controls, surface, 16.0);
            let seat_offset = runtime::Q::axis(V3 { x: 0.0, y: 1.0, z: 0.0 }, vehicles[index].simulation.yaw).rotate(rig().driver_seat);
            let pos = vehicles[index].simulation.position + seat_offset;
            if let Some(driver) = host.entity(entity_id) {
                let _ = driver.teleport_to(host, [f64::from(pos.x), f64::from(pos.y), f64::from(pos.z)], Some([vehicles[index].simulation.yaw.to_degrees(), 0.0]));
            } else {
                vehicles[index].driver = None;
                self.inputs.lock().unwrap_or_else(|e| e.into_inner()).remove(&uuid);
            }
            if tick % 10 == 0 {
                if let Some(player) = host.player(uuid) {
                    let kmh = vehicles[index].simulation.speed.abs() * 3.6;
                    let bars = (vehicles[index].simulation.boost_charge * 8.0).round() as usize;
                    let hud = format!("{:03.0} km/h  [{}{}]", kmh, "█".repeat(bars.min(8)), "·".repeat(8usize.saturating_sub(bars.min(8))));
                    let _ = player.action_bar(host, mod_api::Text::literal(hud));
                }
            }
            index += 1;
        }
        self.inputs.lock().unwrap_or_else(|e| e.into_inner()).retain(|uuid, _| {
            vehicles.iter().any(|vehicle| vehicle.driver.is_some_and(|(driver, _)| driver == *uuid))
        });
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, _: &mut mod_api::ServerStoppingEvent) {
        let mut vehicles = self.vehicles.lock().unwrap_or_else(|e| e.into_inner());
        for vehicle in vehicles.drain(..) { let _ = remove_vehicle(host, &vehicle); }
        self.inputs.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
