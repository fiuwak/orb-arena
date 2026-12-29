//! Local training settings. Angles here are in degrees; aim and camera use radians.
use crate::sim::{aim_dir, Rng};
use godot::builtin::Vector3;
use serde::{Deserialize, Serialize};

pub const INTERVAL: f32 = 0.105;

/// Optical zoom only. Scale angular input by the reciprocal magnification so
/// small corrections near the reticle travel the same distance on screen.
#[derive(Default)]
pub struct Aim {
    pub held: bool,
    blend: f32,
}
impl Aim {
    pub fn advance(&mut self, dt: f32) {
        let step = dt / 0.14;
        self.blend = (self.blend + if self.held {step} else {-step}).clamp(0.,1.);
    }
    pub fn zoom(&self) -> f32 {
        1. + 0.6 * self.blend * self.blend * (3. - 2. * self.blend)
    }
    pub fn fov(&self, base: f32) -> f32 {
        if self.blend == 0. {return base;}
        2. * ((base.to_radians() * 0.5).tan() / self.zoom()).atan().to_degrees()
    }
}
pub const RUST_RPM: u16 = 450;
pub const NAMES: [&str; 4] = ["AK · RUST  /  NEW", "AK · CS2", "VALORANT", "PUBG"];
pub const NOTES: [&str; 4] = [
    "Увод вверх и вправо. В приседе отдача вдвое слабее.",
    "Вертикальный старт, затем увод вбок.",
    "Лёгкие первые выстрелы, короткая дуга.",
    "Резкий подъём, короткие боковые толчки.",
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub spread: bool,
    pub intensity: u16,
    pub recoil: bool,
    pub preset: usize,
    pub strength: [u16; 4],
}

impl Default for Settings {
    fn default() -> Self {
        Self { spread: false, intensity: 100, recoil: false, preset: 0, strength: [100; 4] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Tab(bool),
    Switch,
    Choose(usize),
    Adjust(i16),
    Reset,
}

impl Settings {
    pub fn rust_active(self) -> bool {
        self.recoil && self.preset == 0
    }

    pub fn interval(self) -> f32 {
        if self.rust_active() { 60.0 / RUST_RPM as f32 } else { INTERVAL }
    }

    pub fn sanitize(&mut self) {
        if self.preset >= NAMES.len() { self.preset = 0; }
        self.intensity = self.intensity.clamp(5, 200);
        for value in &mut self.strength { *value = (*value).clamp(5, 200); }
    }

    pub fn enabled(self, recoil: bool) -> bool {
        if recoil { self.recoil } else { self.spread }
    }

    pub fn edit(&mut self, recoil: bool, action: Control) {
        match action {
            Control::Switch => {
                let flag = if recoil { &mut self.recoil } else { &mut self.spread };
                *flag = !*flag;
            }
            Control::Choose(i) if recoil && self.recoil && i < NAMES.len() => self.preset = i,
            Control::Adjust(delta) if self.enabled(recoil) => {
                let pct = if recoil { &mut self.strength[self.preset] } else { &mut self.intensity };
                *pct = (*pct as i32 + delta as i32).clamp(5, 200) as u16;
            }
            Control::Reset if recoil && self.recoil => self.strength[self.preset] = 100,
            Control::Reset if !recoil && self.spread => self.intensity = 100,
            _ => {}
        }
    }

    pub fn radius(self) -> f32 {
        if self.spread { self.intensity as f32 * 0.012 } else { 0.0 }
    }
}

#[derive(Default, Debug)]
pub struct Kick {
    pub side: f32,
    pub rise: f32,
    target_x: f32,
    target_y: f32,
    index: u32,
    drift: f32,
}

impl Kick {
    pub fn view(&self, yaw: f32, pitch: f32) -> (f32, f32) {
        (yaw - self.side.to_radians(), (pitch + self.rise.to_radians()).clamp(-1.5533, 1.5533))
    }

    // Impulse is applied AFTER resolving the shot. Each preset is an original
    // curve with its own ramp, lateral rhythm and recovery.
    pub fn burst_len(&self) -> u32 {
        self.index
    }

    pub fn push(&mut self, cfg: Settings, crouch: f32, rng: &mut Rng) {
        if !cfg.recoil { return; }
        let n = self.index as f32;
        let ramp = (n / 6.0).min(1.0);
        let (x, y) = match cfg.preset {
            0 => {
                // Correlated, per-shot drift, rather than a repeating spray curve.
                // The early shots are stable, then lateral variation builds up.
                let noise = rng.range(-1.0, 1.0);
                self.drift = if self.index == 0 { noise } else { self.drift * 0.62 + noise * 0.38 };
                let heat = (n / 10.0).min(1.0);
                let stance = 1.0 - 0.5 * crouch.clamp(0.0, 1.0);
                let side = 0.24 + 0.18 * ramp + self.drift * (0.13 + 0.62 * heat);
                let rise = 0.76 + 0.20 * ramp + rng.range(-1.0, 1.0) * (0.07 + 0.16 * heat);
                (side * stance, rise * stance)
            }
            1 => (0.87 * ramp * (n * 0.47 - 1.0).sin(), 0.94 - 0.53 * ramp),
            2 => (0.48 * ramp * (n * 0.93).cos(), 0.34 + 0.33 * ramp),
            _ => (0.34 * (n * 2.45).cos(), 1.22 + 0.18 * (n * 1.9).sin()),
        };
        let gain = cfg.strength[cfg.preset] as f32 * 0.01;
        // Leave room for a full training burst at 200% without hitting a hard stop.
        let (max_x, max_y) = if cfg.rust_active() { (40.0, 68.0) } else { (9.0, 19.0) };
        self.target_x = (self.target_x + x * gain).clamp(-max_x, max_x);
        self.target_y = (self.target_y + y * gain).min(max_y);
        // A tap that begins and ends between frames must still kick once.
        self.side += (self.target_x - self.side) * 0.42;
        self.rise += (self.target_y - self.rise) * 0.42;
        self.index = (self.index + 1).min(1_000_000);
    }

    pub fn advance(&mut self, dt: f32, cfg: Settings) {
        if !cfg.recoil { *self = Self::default(); return; }
        if self.index == 0 && self.rise == 0.0 { return; }
        let speed = if cfg.rust_active() { 32.0 } else { 47.0 };
        let attack = (-speed * dt).exp();
        self.side = self.target_x + (self.side - self.target_x) * attack;
        self.rise = self.target_y + (self.rise - self.target_y) * attack;
    }
}

pub struct Weapon {
    pub kick: Kick,
    spread_rng: Rng,
    kick_rng: Rng,
    cooldown: f32,
}

impl Weapon {
    pub fn new(seed: u64) -> Self {
        Self {
            kick: Kick::default(),
            spread_rng: Rng::new(seed),
            kick_rng: Rng::new(seed ^ 0x7d35_481c_a2f6_139b),
            cooldown: 0.0,
        }
    }

    pub fn advance(&mut self, dt: f32, firing: bool, cfg: Settings) {
        self.cooldown = if self.cooldown > 0.0 && firing {
            self.cooldown - dt
        } else {
            (self.cooldown - dt).max(0.0)
        };
        if firing { self.kick.advance(dt, cfg); }
    }

    // Transfer only the displacement already displayed. Cancel the rest, never
    // subtract the player's compensation or touch the firing cooldown.
    pub fn release(&mut self, yaw: &mut f32, pitch: &mut f32) {
        if self.kick.index == 0 { return; }
        (*yaw, *pitch) = self.kick.view(*yaw, *pitch);
        self.kick = Kick::default();
    }

    pub fn fire(&mut self, yaw: f32, pitch: f32, cfg: Settings, crouch: f32) -> Option<Vector3> {
        if self.cooldown > 0.0 { return None; }
        self.cooldown += cfg.interval();
        let (y, p) = self.kick.view(yaw, pitch);
        let forward = aim_dir(y, p);
        self.kick.push(cfg, crouch, &mut self.kick_rng);
        if !cfg.spread { return Some(forward); }
        // Sample a disk in the tangent plane, preserving the cone near vertical aim.
        let radius = cfg.radius().to_radians().tan() * self.spread_rng.f32().sqrt();
        let (s, c) = (self.spread_rng.f32() * std::f32::consts::TAU).sin_cos();
        let right = Vector3::new(y.cos(), 0.0, -y.sin());
        let up = right.cross(forward);
        Some((forward + (right * c + up * s) * radius).normalized())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_stance_and_spread_are_independent_across_bursts() {
        let cfg = Settings { recoil: true, ..Settings::default() };
        let mut standing = Weapon::new(73);
        let mut crouched = Weapon::new(73);
        let mut spread = Weapon::new(73);
        let mut previous = None;
        for _ in 0..4 {
            for shot in 1..=30 {
                for (w, stance, cone) in [
                    (&mut standing, 0.0, false),
                    (&mut crouched, 1.0, false),
                    (&mut spread, 0.0, true),
                ] {
                    let settings = Settings { spread: cone, ..cfg };
                    let d = w.fire(0.0, 0.0, settings, stance).unwrap();
                    if shot == 1 && !cone { assert_eq!(d, Vector3::FORWARD); }
                    w.advance(cfg.interval(), true, settings);
                    assert_eq!(w.kick.burst_len(), shot);
                }
                assert_eq!(standing.kick.view(0.0,0.0), spread.kick.view(0.0,0.0));
                assert_eq!(standing.kick.side, 2.0 * crouched.kick.side);
                assert_eq!(standing.kick.rise, 2.0 * crouched.kick.rise);
            }
            assert!(standing.kick.side > 0.0 && standing.kick.rise > 20.0);
            let end = standing.kick.view(0.0, 0.0);
            assert_ne!(previous, Some(end));
            previous = Some(end);
            for w in [&mut standing, &mut crouched, &mut spread] {
                let (mut yaw,mut pitch) = (0.0,0.0);
                w.release(&mut yaw, &mut pitch);
                w.advance(1.5, false, cfg);
                assert_eq!(w.kick.burst_len(), 0);
                assert!(yaw < 0.0 && pitch > 0.0);
            }
        }
    }

    #[test]
    fn rust_cadence_and_camera_are_stable_across_frame_rates() {
        let cfg = Settings { recoil: true, ..Settings::default() };
        for fps in [24, 30, 60, 144, 240] {
            let mut w = Weapon::new(17);
            for _ in 0..fps*4 {
                w.advance(1.0/fps as f32, true, cfg);
                w.fire(0.0,0.0,cfg,0.0);
            }
            assert_eq!(w.kick.burst_len(), 30, "{fps} fps");
            assert!(w.kick.rise > 24.0 && w.kick.rise < 33.0);
        }
    }

    #[test]
    fn cone_and_recoil_are_independent_for_every_profile() {
        for preset in 0..4 {
            for recoil in [false, true] {
                for spread in [false, true] {
                    let cfg = Settings { recoil, spread, preset, ..Settings::default() };
                    let mut weapon = Weapon::new(73);
                    for i in 0..30 {
                        let (yaw,pitch) = weapon.kick.view(0.7,-0.1);
                        let d = weapon.fire(0.7,-0.1,cfg,0.0).unwrap();
                        assert!((d.length()-1.0).abs()<0.00001);
                        let deviation = (d - aim_dir(yaw,pitch)).length();
                        if spread {
                            assert!(deviation > 0.000001 && deviation < 0.021);
                        } else {
                            assert_eq!(deviation,0.0);
                        }
                        assert_eq!(pitch > -0.1, recoil && i != 0);
                        weapon.advance(cfg.interval(),true,cfg);
                    }
                    let mut look = (0.7,-0.1);
                    let last = weapon.kick.view(look.0,look.1);
                    weapon.release(&mut look.0,&mut look.1);
                    for _ in 0..150 { weapon.advance(0.01,false,cfg); }
                    assert_eq!(weapon.kick.view(look.0,look.1),last);
                }
            }
        }
    }

    #[test]
    fn release_freezes_exact_view_with_mouse_compensation_and_repress() {
        for preset in 0..4 {
            let cfg = Settings { preset, recoil:true, ..Default::default() };
            for count in [1,3,28] {
                let mut w = Weapon::new(77);
                let (mut y,mut p) = (0.51,-0.32);
                for _ in 0..count {
                    w.advance(cfg.interval(),true,cfg);
                    w.fire(y,p,cfg,0.0).unwrap();
                    y -= 0.004;
                    p += 0.002;
                }
                w.advance(0.012,true,cfg);
                let last = w.kick.view(y,p);
                w.release(&mut y,&mut p);
                assert_eq!((y,p),last);
                assert_eq!(w.kick.burst_len(),0);
                assert!(w.fire(y,p,cfg,0.0).is_none());
                for _ in 0..180 {
                    w.advance(0.01,false,cfg);
                    assert_eq!(w.kick.view(y,p),last);
                }
                y += 0.12;
                p -= 0.18;
                assert_eq!(w.fire(y,p,cfg,0.0).unwrap(),aim_dir(y,p));
                assert_eq!(w.kick.burst_len(),1);
            }
        }
    }

    #[test]
    fn continuous_fire_keeps_cadence_and_does_not_bank_idle_time() {
        for fps in [24,30,60,144,240] {
            let mut w = Weapon::new(1);
            let cfg = Settings::default();
            // Pull trigger at t=0, then hold through the frame at t=10.
            let mut count = usize::from(w.fire(0.0,0.0,cfg,0.0).is_some());
            for _ in 0..10*fps {
                w.advance(1.0/fps as f32,true,cfg);
                if w.fire(0.0,0.0,cfg,0.0).is_some() { count+=1; }
            }
            assert_eq!(count,96,"at {fps} fps");
            w.advance(10.0,false,cfg);
            assert!(w.fire(0.0,0.0,cfg,0.0).is_some());
            assert!(w.fire(0.0,0.0,cfg,0.0).is_none());
        }
    }

    #[test]
    fn profiles_keep_individual_gain_and_disabled_controls_are_inert() {
        let mut cfg = Settings::default();
        cfg.edit(true,Control::Adjust(-50));
        cfg.edit(false,Control::Adjust(100));
        assert_eq!(cfg,Settings::default());
        cfg.edit(true,Control::Switch);
        for i in 0..4 {
            cfg.edit(true,Control::Choose(i));
            cfg.edit(true,Control::Adjust(5*(i as i16+1)));
        }
        cfg.edit(true,Control::Reset);
        assert_eq!(cfg.strength,[105,110,115,100]);
        let mut kick = Kick::default();
        kick.push(cfg, 0.0, &mut Rng::new(1));
        kick.advance(0.07,cfg);
        assert!(kick.rise > 0.0);
        cfg.edit(true,Control::Switch);
        kick.advance(0.0,cfg);
        assert_eq!(kick.view(0.0,0.0),(0.0,0.0));
    }
}
