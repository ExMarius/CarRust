//! Dependency-free deterministic two-axle vehicle simulation and fixed-size render transforms.
//! Axes: +X forward, +Y up, +Z left. Call `Rig::from_json` once at startup, never in tick.
use core::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 { pub x:f32, pub y:f32, pub z:f32 }
impl V3 { pub const ZERO:Self=Self{x:0.0,y:0.0,z:0.0}; pub fn len(self)->f32{(self.x*self.x+self.y*self.y+self.z*self.z).sqrt()} }
impl Add for V3 { type Output=Self; fn add(self,r:Self)->Self{Self{x:self.x+r.x,y:self.y+r.y,z:self.z+r.z}} }
impl AddAssign for V3 { fn add_assign(&mut self,r:Self){*self=*self+r;} }
impl Sub for V3 { type Output=Self; fn sub(self,r:Self)->Self{Self{x:self.x-r.x,y:self.y-r.y,z:self.z-r.z}} }
impl Mul<f32> for V3 { type Output=Self; fn mul(self,s:f32)->Self{Self{x:self.x*s,y:self.y*s,z:self.z*s}} }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Q { pub x:f32,pub y:f32,pub z:f32,pub w:f32 }
impl Q {
    pub const ID:Self=Self{x:0.0,y:0.0,z:0.0,w:1.0};
    pub fn axis(a:V3,t:f32)->Self{let h=t*0.5;let s=h.sin();Self{x:a.x*s,y:a.y*s,z:a.z*s,w:h.cos()}}
    pub fn mul(self,b:Self)->Self{Self{x:self.w*b.x+self.x*b.w+self.y*b.z-self.z*b.y,y:self.w*b.y-self.x*b.z+self.y*b.w+self.z*b.x,z:self.w*b.z+self.x*b.y-self.y*b.x+self.z*b.w,w:self.w*b.w-self.x*b.x-self.y*b.y-self.z*b.z}}
    pub fn rotate(self,v:V3)->V3{let qv=V3{x:self.x,y:self.y,z:self.z};let t=cross(qv,v)*2.0;v+t*self.w+cross(qv,t)}
}
fn cross(a:V3,b:V3)->V3{V3{x:a.y*b.z-a.z*b.y,y:a.z*b.x-a.x*b.z,z:a.x*b.y-a.y*b.x}}

#[derive(Clone,Copy,Debug)] pub struct Rig { pub offsets:[V3;6], pub wheel_radius:f32, pub wheelbase:f32, pub track:f32 }
impl Rig {
    /// Parse six `"offset":[x,y,z]` arrays in rig part order. Run once, before simulation.
    /// No heap allocations; malformed/missing coordinates return `None`.
    pub fn from_json(src:&str)->Option<Self>{
        let mut offsets=[V3::ZERO;6]; let mut rest=src;
        for slot in &mut offsets {
            let at=rest.find("\"offset\"")?; rest=&rest[at+8..]; let open=rest.find('[')?; rest=&rest[open+1..];
            let mut values=[0.0f32;3];
            for v in &mut values {
                let start=rest.find(|c:char| c.is_ascii_digit()||c=='-'||c=='+')?; rest=&rest[start..];
                let end=rest.find(|c:char| !(c.is_ascii_digit()||c=='.'||c=='-'||c=='+'||c=='e'||c=='E')).unwrap_or(rest.len());
                *v=rest[..end].parse().ok()?; rest=&rest[end..];
            }
            *slot=V3{x:values[0],y:values[1],z:values[2]};
        }
        Some(Self{offsets,wheel_radius:json_number(src,"wheel_radius")?,wheelbase:json_number(src,"wheelbase")?,track:json_number(src,"track")?})
    }
}
fn json_number(s:&str,key:&str)->Option<f32>{let at=s.find(key)?+key.len();let tail=&s[at..];let start=tail.find(|c:char|c.is_ascii_digit()||c=='-'||c=='+')?;let t=&tail[start..];let end=t.find(|c:char|!(c.is_ascii_digit()||c=='.'||c=='-'||c=='+'||c=='e'||c=='E')).unwrap_or(t.len());t[..end].parse().ok()}

#[derive(Clone,Copy,Debug,Default)] pub struct Controls { pub throttle:f32, pub steer:f32, pub brake:bool, pub drift:bool, pub boost:bool, pub lower:bool }
impl Controls {
    /// Key mapping adapter: W/S throttle/reverse, A/D steering, Space drift+boost, Shift lower.
    pub fn from_keys(w:bool,a:bool,s:bool,d:bool,space:bool,shift:bool)->Self {
        Self { throttle:(w as i8-s as i8) as f32, steer:(a as i8-d as i8) as f32,
            brake:false, drift:space, boost:space, lower:shift }
    }
}
#[derive(Clone,Copy,Debug)] pub struct Surface { pub grip:f32,pub rolling_drag:f32 }
impl Default for Surface { fn default()->Self{Self{grip:1.0,rolling_drag:0.018}} }
#[derive(Clone,Copy,Debug,Default,PartialEq)] pub struct Transform { pub position:V3,pub rotation:Q }
#[derive(Clone,Copy,Debug,Default)] pub struct TickResult { pub dirty:bool,pub fine_detail:bool,pub transforms:[Transform;6] }
#[derive(Clone,Copy,Debug)] pub struct Vehicle { pub position:V3,pub yaw:f32,pub speed:f32,pub lateral_speed:f32,pub wheel_spin:f32,pub steer:f32,pub boost_charge:f32,pub lowered:f32, pub(crate) last:[Transform;6], pub(crate) has_last:bool }
impl Default for Vehicle { fn default()->Self{Self{position:V3::ZERO,yaw:0.0,speed:0.0,lateral_speed:0.0,wheel_spin:0.0,steer:0.0,boost_charge:0.0,lowered:0.0,last:[Transform::default();6],has_last:false}} }
impl Vehicle {
    /// Fixed-size, allocation-free tick. `dt` is seconds (normally 0.05 at 20 TPS).
    pub fn tick(&mut self, c:Controls, surface:Surface, rig:&Rig, dt:f32, nearest_player:f32)->TickResult {
        let dt=dt.clamp(0.0,0.1); let grip=surface.grip.clamp(0.05,2.0); let steer=c.steer.clamp(-1.0,1.0);
        let throttle=c.throttle.clamp(-1.0,1.0);
        let opposing=throttle*self.speed<0.0;
        if c.brake || (opposing && self.speed.abs()>0.25) { self.speed*= (1.0-6.5*dt).max(0.0); }
        else { let boost=if c.boost&&self.boost_charge>0.0{1.0+self.boost_charge*0.45}else{1.0}; self.speed+=throttle*9.0*boost*dt; }
        self.speed-=self.speed*surface.rolling_drag.max(0.0)*dt;
        self.speed=self.speed.clamp(-9.0,48.0);
        // Torque vectoring/burnout charge: sustained throttle + steering while almost stopped.
        let burnout=throttle.abs()>0.75&&steer.abs()>0.35&&self.speed.abs()<3.5;
        if burnout { self.boost_charge=(self.boost_charge+dt*0.28).min(1.0); } else { self.boost_charge=(self.boost_charge-dt*0.12).max(0.0); }
        let max_angle=0.58/(1.0+self.speed.abs()*0.055); self.steer=steer*max_angle;
        let yaw_rate=if rig.wheelbase>0.01 {self.speed/rig.wheelbase*self.steer.tan()} else {0.0};
        self.yaw+=yaw_rate*dt;
        let drift_factor=if c.drift {0.22}else{1.0};
        let lateral_target=if c.drift { -yaw_rate*self.speed*0.48 } else {0.0};
        self.lateral_speed+=(lateral_target-self.lateral_speed)*(grip*drift_factor*5.0*dt).min(1.0);
        let forward=V3{x:self.yaw.cos(),y:0.0,z:self.yaw.sin()}; let side=V3{x:-self.yaw.sin(),y:0.0,z:self.yaw.cos()};
        self.position+=(forward*self.speed+side*self.lateral_speed)*dt;
        self.wheel_spin+=self.speed/rig.wheel_radius.max(0.05)*dt;
        let target_lower=if c.lower{1.0}else{0.0}; self.lowered+=(target_lower-self.lowered)*(5.0*dt).min(1.0);
        let body_q=Q::axis(V3{x:0.0,y:1.0,z:0.0},self.yaw);
        let mut out=[Transform::default();6];
        for i in 0..6 {
            let offset=rig.offsets[i]; let local=if i==0{V3{x:offset.x,y:offset.y-self.lowered*0.12,z:offset.z}}else{offset};
            let mut rot=body_q;
            if (1..=4).contains(&i) {
                let steer_q=if i<=2{Q::axis(V3{x:0.0,y:1.0,z:0.0},self.steer)}else{Q::ID};
                // Wheel OBJ is authored in the local XY plane; its axle/spin pivot is local +Z.
                let spin=Q::axis(V3{x:0.0,y:0.0,z:1.0},self.wheel_spin);
                rot=body_q.mul(steer_q).mul(spin);
            } else if i==5 { rot=body_q.mul(Q::axis(V3{x:1.0,y:0.0,z:0.0},self.steer*1.8)); }
            out[i]=Transform{position:self.position+body_q.rotate(local),rotation:rot};
        }
        let dirty=!self.has_last || out.iter().zip(self.last.iter()).any(|(a,b)| (a.position-b.position).len()>0.0002 || (a.rotation.x-b.rotation.x).abs()>0.0001 || (a.rotation.y-b.rotation.y).abs()>0.0001 || (a.rotation.z-b.rotation.z).abs()>0.0001 || (a.rotation.w-b.rotation.w).abs()>0.0001);
        if dirty {self.last=out;self.has_last=true;}
        TickResult{dirty,fine_detail:nearest_player<=48.0,transforms:out}
    }
}

#[cfg(test)] mod tests {
    use super::*;
    const RIG:&str="{\"wheel_radius\":0.46,\"wheelbase\":2.9,\"track\":1.76,\"parts\":[{\"offset\":[0,0.42,0]},{\"offset\":[1.42,0.46,0.88]},{\"offset\":[1.42,0.46,-0.88]},{\"offset\":[-1.48,0.46,0.88]},{\"offset\":[-1.48,0.46,-0.88]},{\"offset\":[0.63,0.95,-0.39]}]}";
    #[test] fn reads_all_rig_offsets(){let r=Rig::from_json(RIG).unwrap();assert_eq!(r.offsets[1].x,1.42);assert_eq!(r.offsets[5].z,-0.39);}
    #[test] fn maps_requested_keys(){let c=Controls::from_keys(true,true,false,false,true,true);assert_eq!(c.throttle,1.0);assert_eq!(c.steer,1.0);assert!(c.drift&&c.boost&&c.lower);}
    #[test] fn accelerates_and_emits_then_culls_redundant_updates(){let r=Rig::from_json(RIG).unwrap();let mut v=Vehicle::default();let a=v.tick(Controls{throttle:1.0,..Controls::default()},Surface::default(),&r,0.05,12.0);assert!(a.dirty);assert!(v.speed>0.0);let b=v.tick(Controls::default(),Surface::default(),&r,0.0,90.0);assert!(!b.fine_detail);assert!(!b.dirty);}
    #[test] fn reverse_input_brakes_then_reverses(){let r=Rig::from_json(RIG).unwrap();let mut v=Vehicle::default();v.speed=1.0;for _ in 0..80{v.tick(Controls::from_keys(false,false,true,false,false,false),Surface::default(),&r,0.05,5.0);}assert!(v.speed<0.0);}
    #[test] fn drift_and_burnout_charge(){let r=Rig::from_json(RIG).unwrap();let mut v=Vehicle::default();for _ in 0..3{v.tick(Controls{throttle:1.0,steer:0.8,drift:true,..Controls::default()},Surface::default(),&r,0.05,8.0);}assert!(v.boost_charge>0.0);assert!(v.lateral_speed!=0.0);}
}
