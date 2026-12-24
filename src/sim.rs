use crate::map::{ray_sphere, MapDef, EYE_HEIGHT, MOVE_SPEED, PLAYER_RADIUS};
use godot::builtin::Vector3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

pub const KILL_BONUS: u32 = 50;
pub const BODY_DAMAGE: u32 = 20;
pub const HEAD_DAMAGE: u32 = 60;
pub const MAX_HP: i32 = 100;

/// Body is a vertical capsule stretched from the floor up to the head.
pub const BODY_RADIUS: f32 = 0.50;
pub const BODY_HEIGHT: f32 = 1.72;
/// Head is a large sphere sitting on top of the body.
pub const HEAD_RADIUS: f32 = 0.32;
pub const HEAD_CENTER_Y: f32 = 1.98;
/// PvP respawn delay and spawn protection (seconds).
pub const PVP_RESPAWN_DELAY: f32 = 1.6;
pub const PVP_INVULN: f32 = 1.0;

/// Enemy speed multipliers offered by the unlimited solo mode (1.0x at UNLIM_DEFAULT).
pub const UNLIM_SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.5, 2.0, 3.0];
/// Enemy size multipliers offered by the unlimited solo mode.
pub const UNLIM_SIZES: [f32; 5] = [0.5, 0.75, 1.0, 1.5, 2.0];
/// Index of 1.0x inside both unlimited multiplier tables.
pub const UNLIM_DEFAULT: usize = 2;
/// Number of targets active in the unlimited solo mode.
pub const UNLIM_COUNT: usize = 12;

/// Formats a multiplier for the UI: 0.75 -> "0.75×", 2.0 -> "2×".
pub fn mult_label(m: f32) -> String {
    if (m - m.round()).abs() < 0.001 {
        format!("{}×", m.round() as i32)
    } else {
        format!("{}×", m)
    }
}

/// Clamps a multiplier index to the valid table range.
pub fn clamp_unlim_speed(idx: usize) -> usize {
    idx.min(UNLIM_SPEEDS.len() - 1)
}

pub fn clamp_unlim_size(idx: usize) -> usize {
    idx.min(UNLIM_SIZES.len() - 1)
}

pub fn damage_for(part: u8) -> u32 {
    if part == 1 {
        HEAD_DAMAGE
    } else {
        BODY_DAMAGE
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Arena,
    Static,
    Strafe,
    Micro,
    Unlimited,
}

impl Mode {
    pub const ALL: [Mode; 5] = [Mode::Arena, Mode::Static, Mode::Strafe, Mode::Micro, Mode::Unlimited];

    pub fn id(self) -> u8 {
        match self {
            Mode::Arena => 0,
            Mode::Static => 1,
            Mode::Strafe => 2,
            Mode::Micro => 3,
            Mode::Unlimited => 4,
        }
    }

    pub fn from_id(v: u8) -> Mode {
        match v {
            1 => Mode::Static,
            2 => Mode::Strafe,
            3 => Mode::Micro,
            4 => Mode::Unlimited,
            _ => Mode::Arena,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Arena => "АРЕНА",
            Mode::Static => "СТАТИКА",
            Mode::Strafe => "СТРЕЙФ",
            Mode::Micro => "МИКРО",
            Mode::Unlimited => "БЕЗ ОГРАНИЧЕНИЙ",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Mode::Arena => "Подвижные цели по всей карте",
            Mode::Static => "Неподвижные мишени — чистая точность",
            Mode::Strafe => "Цели быстро ходят по линиям",
            Mode::Micro => "Маленькие юркие цели в центре",
            Mode::Unlimited => "Бесконечный матч · выберите скорость и размер врагов",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Mode::Arena => "arena",
            Mode::Static => "static",
            Mode::Strafe => "strafe",
            Mode::Micro => "micro",
            Mode::Unlimited => "unlimited",
        }
    }

    /// True for the endless solo mode: no match timer, bots keep respawning.
    pub fn endless(self) -> bool {
        matches!(self, Mode::Unlimited)
    }
}

pub fn parse_mode_key(s: &str) -> Mode {
    match s {
        "static" => Mode::Static,
        "strafe" => Mode::Strafe,
        "micro" => Mode::Micro,
        "unlimited" | "endless" | "infinite" => Mode::Unlimited,
        _ => Mode::Arena,
    }
}

pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let s = seed.wrapping_mul(2685821657736338717).wrapping_add(0x9E3779B97F4A7C15);
        Self { state: if s == 0 { 0x123456789ABCDEF } else { s } }
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        (x.wrapping_mul(0x2545F4914F6CDD1D) >> 32) as u32
    }

    pub fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16777216.0
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }

    pub fn usize(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u32() as usize) % n
        }
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: u32,
    pub pos: Vector3,
    /// Network target position (only used on clients for interpolation).
    pub target: Vector3,
    pub hp: i32,
    pub alive: bool,
    pub respawn: f32,
    pub base: Vector3,
    pub axis: Vector3,
    pub amp: f32,
    pub speed: f32,
    pub phase: f32,
    pub dir: Vector3,
    pub turn: f32,
    pub scale: f32,
    pub kind: u8,
    pub flash: f32,
    pub spawn_anim: f32,
}

impl Enemy {
    pub fn blank(id: u32) -> Self {
        Self {
            id,
            pos: Vector3::new(0.0, 0.0, 0.0),
            target: Vector3::new(0.0, 0.0, 0.0),
            hp: MAX_HP,
            alive: true,
            respawn: 0.0,
            base: Vector3::new(0.0, 0.0, 0.0),
            axis: Vector3::new(1.0, 0.0, 0.0),
            amp: 0.0,
            speed: 0.0,
            phase: 0.0,
            dir: Vector3::new(1.0, 0.0, 0.0),
            turn: 1.0,
            scale: 1.0,
            kind: 0,
            flash: 0.0,
            spawn_anim: 1.0,
        }
    }

    pub fn body_center(&self) -> Vector3 {
        Vector3::new(self.pos.x, self.pos.y + (BODY_HEIGHT * 0.5) * self.scale, self.pos.z)
    }

    pub fn head_center(&self) -> Vector3 {
        Vector3::new(self.pos.x, self.pos.y + HEAD_CENTER_Y * self.scale, self.pos.z)
    }

    pub fn body_r(&self) -> f32 {
        BODY_RADIUS * self.scale
    }

    pub fn body_height(&self) -> f32 {
        BODY_HEIGHT * self.scale
    }

    pub fn head_r(&self) -> f32 {
        HEAD_RADIUS * self.scale
    }
}

/// Deterministic, well-spaced initial spawns for a PvP roster of `n` players.
pub fn pick_spawn_points(map: &MapDef, n: usize) -> Vec<Vector3> {
    let mut out: Vec<Vector3> = Vec::with_capacity(n);
    for sp in &map.player_spawns {
        if out.len() >= n {
            break;
        }
        if out.iter().all(|p| (p.x - sp.x).hypot(p.z - sp.z) >= 3.0) {
            out.push(*sp);
        }
    }
    if out.len() < n {
        for c in &map.spawn_candidates {
            if out.len() >= n {
                break;
            }
            if out.iter().all(|p| (p.x - c.x).hypot(p.z - c.z) >= 8.0) {
                out.push(*c);
            }
        }
    }
    let fallback = map
        .player_spawns
        .first()
        .copied()
        .unwrap_or(Vector3::new(0.0, 0.0, 32.0));
    while out.len() < n {
        out.push(fallback);
    }
    out
}

/// Picks a respawn point as far as possible from the currently alive players.
pub fn pick_respawn(map: &MapDef, rng: &mut Rng, avoid: &[Vector3]) -> Vector3 {
    let n = map.spawn_candidates.len();
    if n == 0 {
        return map
            .player_spawns
            .first()
            .copied()
            .unwrap_or(Vector3::new(0.0, 0.0, 32.0));
    }
    let mut best = map.spawn_candidates[0];
    let mut best_d = -1.0f32;
    for _ in 0..48 {
        let c = map.spawn_candidates[rng.usize(n)];
        let mut d = f32::MAX;
        for a in avoid {
            let dd = (c.x - a.x).hypot(c.z - a.z);
            if dd < d {
                d = dd;
            }
        }
        if d > best_d {
            best_d = d;
            best = c;
        }
        if d >= 12.0 {
            break;
        }
    }
    best
}

pub fn pick_spawn(map: &MapDef, rng: &mut Rng, avoid: &[Vector3], min_dist: f32) -> Vector3 {
    let n = map.spawn_candidates.len();
    if n == 0 {
        return Vector3::new(0.0, 0.0, 0.0);
    }
    for _ in 0..48 {
        let c = map.spawn_candidates[rng.usize(n)];
        let mut ok = true;
        for a in avoid {
            let dx = c.x - a.x;
            let dz = c.z - a.z;
            if (dx * dx + dz * dz).sqrt() < min_dist {
                ok = false;
                break;
            }
        }
        if ok {
            return c;
        }
    }
    map.spawn_candidates[rng.usize(n)]
}

fn random_dir(rng: &mut Rng) -> Vector3 {
    let a = rng.range(0.0, TAU);
    Vector3::new(a.cos(), 0.0, a.sin())
}

fn respawn_delay(mode: Mode) -> f32 {
    match mode {
        Mode::Arena => 0.95,
        Mode::Static => 0.55,
        Mode::Strafe => 0.72,
        Mode::Micro => 0.62,
        Mode::Unlimited => 0.95,
    }
}

fn revive_enemy(e: &mut Enemy, mode: Mode, map: &MapDef, rng: &mut Rng, avoid: &[Vector3]) {
    e.alive = true;
    e.hp = MAX_HP;
    e.flash = 0.0;
    e.spawn_anim = 0.0;
    e.respawn = 0.0;
    match mode {
        Mode::Arena | Mode::Unlimited => {
            e.base = pick_spawn(map, rng, avoid, 7.5);
            e.pos = e.base;
            e.dir = random_dir(rng);
            e.turn = rng.range(0.6, 1.8);
        }
        Mode::Static => {
            e.pos = e.base;
        }
        Mode::Strafe => {
            e.phase = rng.range(0.0, TAU);
        }
        Mode::Micro => {
            e.phase = rng.range(0.0, TAU);
        }
    }
    e.target = e.pos;
}

/// Spawns bots; `speed_mul` and `size_mul` are applied to the unlimited mode only
/// (other modes always use their canonical tuning).
pub fn spawn_enemies_tuned(
    mode: Mode,
    map: &MapDef,
    rng: &mut Rng,
    avoid: &[Vector3],
    speed_mul: f32,
    size_mul: f32,
) -> Vec<Enemy> {
    let count = match mode {
        Mode::Arena => 12,
        Mode::Static => 12,
        Mode::Strafe => 8,
        Mode::Micro => 12,
        Mode::Unlimited => UNLIM_COUNT,
    };
    let speed_mul = if speed_mul.is_finite() { speed_mul.clamp(0.25, 4.0) } else { 1.0 };
    let size_mul = if size_mul.is_finite() { size_mul.clamp(0.35, 2.5) } else { 1.0 };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let mut e = Enemy::blank((i + 1) as u32);
        match mode {
            Mode::Arena => {
                e.scale = 1.0;
                e.kind = 0;
                e.speed = rng.range(2.1, 3.4);
                e.phase = rng.range(0.0, TAU);
            }
            Mode::Static => {
                e.scale = 1.0;
                e.kind = 0;
                e.base = map.static_spawns[i % map.static_spawns.len()];
            }
            Mode::Strafe => {
                e.scale = 1.0;
                e.kind = 0;
                let lane = map.lanes[i % map.lanes.len()];
                e.base = Vector3::new(lane.x, 0.0, lane.z);
                e.axis = if lane.along_x {
                    Vector3::new(1.0, 0.0, 0.0)
                } else {
                    Vector3::new(0.0, 0.0, 1.0)
                };
                e.amp = lane.amp;
                e.speed = lane.speed * 0.62;
                e.phase = rng.range(0.0, TAU);
            }
            Mode::Micro => {
                e.scale = 0.58;
                e.kind = 1;
                e.base = map.micro_centers[i % map.micro_centers.len()];
                e.axis = Vector3::new(1.0, 0.0, 0.0);
                e.amp = 1.0;
                e.speed = rng.range(4.2, 5.8);
                e.phase = rng.range(0.0, TAU);
            }
            Mode::Unlimited => {
                e.scale = size_mul;
                e.kind = 0;
                e.speed = rng.range(2.1, 3.4) * speed_mul;
                e.phase = rng.range(0.0, TAU);
            }
        }
        e.axis = if e.axis.x == 0.0 && e.axis.z == 0.0 {
            Vector3::new(1.0, 0.0, 0.0)
        } else {
            e.axis
        };
        revive_enemy(&mut e, mode, map, rng, avoid);
        e.spawn_anim = 1.0;
        out.push(e);
    }
    out
}

pub fn update_enemies(
    enemies: &mut [Enemy],
    mode: Mode,
    map: &MapDef,
    dt: f32,
    time: f32,
    rng: &mut Rng,
    avoid: &[Vector3],
) {
    for e in enemies.iter_mut() {
        e.flash = (e.flash - dt).max(0.0);
        if e.spawn_anim < 1.0 {
            e.spawn_anim = (e.spawn_anim + dt * 4.8).min(1.0);
        }
        if !e.alive {
            e.respawn -= dt;
            if e.respawn <= 0.0 {
                revive_enemy(e, mode, map, rng, avoid);
            }
            continue;
        }
        match mode {
            Mode::Arena | Mode::Unlimited => {
                e.turn -= dt;
                if e.turn <= 0.0 {
                    let a = rng.range(0.0, TAU);
                    e.dir = Vector3::new(a.cos(), 0.0, a.sin());
                    e.turn = rng.range(0.9, 2.3);
                }
                let wob = Vector3::new(-e.dir.z, 0.0, e.dir.x) * ((time * 1.6 + e.phase).sin() * 0.55);
                let vel = e.dir * e.speed + wob;
                let delta = vel * dt;
                // Collision radius follows the target size, like its hitbox.
                let radius = (0.52 * e.scale).max(0.18);
                let (npos, moved) = map.move_circle(e.pos, delta, radius);
                let expect = e.speed * dt * 0.4;
                if moved < expect {
                    let a = rng.range(0.0, TAU);
                    e.dir = Vector3::new(a.cos(), 0.0, a.sin());
                    e.turn = rng.range(0.8, 1.6);
                }
                e.pos = Vector3::new(npos.x, 0.0, npos.z);
                e.target = e.pos;
            }
            Mode::Static => {}
            Mode::Strafe => {
                let a = e.phase + time * e.speed;
                let s = a.sin();
                e.pos = Vector3::new(e.base.x + e.axis.x * s * e.amp, 0.0, e.base.z + e.axis.z * s * e.amp);
                e.target = e.pos;
            }
            Mode::Micro => {
                let a = e.phase + time * e.speed;
                let ox = a.sin() * e.amp;
                let oz = (a * 2.0 + 1.7).sin() * e.amp * 0.72;
                e.pos = Vector3::new(e.base.x + ox, 0.0, e.base.z + oz);
                e.target = e.pos;
            }
        }
    }
}

/// Advances visual timers only (used on clients, which do not simulate movement).
pub fn tick_enemy_visuals(enemies: &mut [Enemy], dt: f32) {
    for e in enemies.iter_mut() {
        e.flash = (e.flash - dt).max(0.0);
        if e.spawn_anim < 1.0 {
            e.spawn_anim = (e.spawn_anim + dt * 4.8).min(1.0);
        }
    }
}

pub fn mark_dead(e: &mut Enemy, mode: Mode) {
    e.alive = false;
    e.hp = 0;
    e.respawn = respawn_delay(mode);
}

#[derive(Clone, Debug)]
pub struct RayHit {
    pub index: usize,
    pub enemy_id: u32,
    pub part: u8,
    pub t: f32,
    pub point: Vector3,
}

/// Ray vs vertical capsule (axis segment from y0 to y1 at x = cx, z = cz, radius r).
fn ray_capsule_y(origin: Vector3, dir: Vector3, cx: f32, cz: f32, y0: f32, y1: f32, r: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    let mut consider = |t: f32| {
        if t > 0.0 && best.map_or(true, |b| t < b) {
            best = Some(t);
        }
    };
    // Cylindrical side
    let ox = origin.x - cx;
    let oz = origin.z - cz;
    let a = dir.x * dir.x + dir.z * dir.z;
    if a > 1e-9 {
        let b = 2.0 * (ox * dir.x + oz * dir.z);
        let c = ox * ox + oz * oz - r * r;
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let sq = disc.sqrt();
            for t in [(-b - sq) / (2.0 * a), (-b + sq) / (2.0 * a)] {
                let y = origin.y + dir.y * t;
                if y >= y0 && y <= y1 {
                    consider(t);
                }
            }
        }
    }
    // Rounded caps
    for yc in [y0, y1] {
        if let Some(t) = ray_sphere(origin, dir, Vector3::new(cx, yc, cz), r) {
            consider(t);
        }
    }
    best
}

/// PvP hit against another player. `part` is 1 for head, 0 for body.
#[derive(Clone, Debug)]
pub struct PlayerHit {
    pub id: u32,
    pub part: u8,
    pub t: f32,
    pub point: Vector3,
}

/// Ray against all living, vulnerable players except the shooter.
pub fn raycast_players(
    players: &BTreeMap<u32, PlayerState>,
    shooter: u32,
    origin: Vector3,
    dir: Vector3,
    max_t: f32,
) -> Option<PlayerHit> {
    let mut best: Option<PlayerHit> = None;
    for (&id, p) in players.iter() {
        if id == shooter || !p.alive || p.invuln > 0.0 {
            continue;
        }
        // Generous head sphere.
        let head_t = ray_sphere(origin, dir, p.head_center(), HEAD_RADIUS)
            .filter(|t| *t > 0.0 && *t < max_t);
        // Body capsule stretched from the floor up to the head.
        let y_bot = p.pos.y + BODY_RADIUS;
        let y_top = p.pos.y + BODY_HEIGHT - BODY_RADIUS;
        let body_t = ray_capsule_y(origin, dir, p.pos.x, p.pos.z, y_bot, y_top, BODY_RADIUS)
            .filter(|t| *t > 0.0 && *t < max_t);
        // The head sphere overlaps the top of the body capsule, so prefer the head
        // whenever both are hit at nearly the same distance.
        let local = match (head_t, body_t) {
            (Some(ht), Some(bt)) => {
                if ht <= bt + 0.25 {
                    Some((1u8, ht))
                } else {
                    Some((0u8, bt))
                }
            }
            (Some(ht), None) => Some((1u8, ht)),
            (None, Some(bt)) => Some((0u8, bt)),
            (None, None) => None,
        };
        if let Some((part, t)) = local {
            if best.as_ref().map_or(true, |b| t < b.t) {
                best = Some(PlayerHit { id, part, t, point: origin + dir * t });
            }
        }
    }
    best
}

pub fn raycast_enemies(enemies: &[Enemy], origin: Vector3, dir: Vector3, max_t: f32) -> Option<RayHit> {
    let mut best: Option<RayHit> = None;
    for (i, e) in enemies.iter().enumerate() {
        if !e.alive {
            continue;
        }
        let head_t = ray_sphere(origin, dir, e.head_center(), e.head_r())
            .filter(|t| *t > 0.0 && *t < max_t);
        let r = e.body_r();
        let y_bot = e.pos.y + r;
        let y_top = e.pos.y + e.body_height() - r;
        let body_t = ray_capsule_y(origin, dir, e.pos.x, e.pos.z, y_bot, y_top, r)
            .filter(|t| *t > 0.0 && *t < max_t);
        let local = match (head_t, body_t) {
            (Some(ht), Some(bt)) => {
                if ht <= bt + 0.25 {
                    Some((1u8, ht))
                } else {
                    Some((0u8, bt))
                }
            }
            (Some(ht), None) => Some((1u8, ht)),
            (None, Some(bt)) => Some((0u8, bt)),
            (None, None) => None,
        };
        if let Some((part, t)) = local {
            if best.as_ref().map_or(true, |b| t < b.t) {
                let point = origin + dir * t;
                best = Some(RayHit { index: i, enemy_id: e.id, part, t, point });
            }
        }
    }
    best
}

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
pub struct PlayerStats {
    pub score: i32,
    pub kills: u32,
    pub headshots: u32,
    pub shots: u32,
    pub hits: u32,
    pub damage: u32,
    pub streak: u32,
    pub best_streak: u32,
}

impl PlayerStats {
    pub fn accuracy(&self) -> f32 {
        if self.shots == 0 {
            0.0
        } else {
            (self.hits as f32 / self.shots as f32 * 100.0).clamp(0.0, 100.0)
        }
    }

    pub fn hs_rate(&self) -> f32 {
        if self.kills == 0 {
            0.0
        } else {
            self.headshots as f32 / self.kills as f32 * 100.0
        }
    }

    pub fn record_shot(&mut self) {
        self.shots += 1;
    }

    /// Registers a hit and returns the score gained.
    pub fn record_hit(&mut self, part: u8, killed: bool) -> i32 {
        let dmg = damage_for(part) as i32;
        self.hits += 1;
        self.damage += dmg as u32;
        self.score += dmg;
        let mut gain = dmg;
        if killed {
            self.kills += 1;
            if part == 1 {
                self.headshots += 1;
            }
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
            self.score += KILL_BONUS as i32;
            gain += KILL_BONUS as i32;
        }
        gain
    }
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub id: u32,
    pub name: String,
    pub pos: Vector3,
    /// Vertical velocity in m/s (negative while falling).
    pub vel_y: f32,
    pub grounded: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub stats: PlayerStats,
    /// Client-side network interpolation target.
    pub target: Vector3,
    pub has_target: bool,
    // PvP state (host authoritative)
    pub hp: i32,
    pub alive: bool,
    pub respawn: f32,
    pub invuln: f32,
    pub flash: f32,
    /// Host-side guard (seconds) that ignores stale client positions right after respawn.
    pub spawn_hold: f32,
}

impl PlayerState {
    pub fn new(id: u32, name: &str, pos: Vector3, yaw: f32) -> Self {
        Self {
            id,
            name: name.to_string(),
            pos,
            vel_y: 0.0,
            grounded: true,
            yaw,
            pitch: 0.0,
            stats: PlayerStats::default(),
            target: pos,
            has_target: false,
            hp: MAX_HP,
            alive: true,
            respawn: 0.0,
            invuln: 0.0,
            flash: 0.0,
            spawn_hold: 0.0,
        }
    }

    pub fn eye(&self) -> Vector3 {
        Vector3::new(self.pos.x, self.pos.y + EYE_HEIGHT, self.pos.z)
    }

    /// Teleports the player and clears any vertical momentum (spawn/respawn).
    pub fn place_at(&mut self, pos: Vector3, yaw: f32) {
        self.pos = pos;
        self.target = pos;
        self.has_target = false;
        self.vel_y = 0.0;
        self.grounded = true;
        self.yaw = yaw;
        self.pitch = 0.0;
    }

    /// Shared local movement step: horizontal input + jump + gravity/collision.
    pub fn step_move(&mut self, map: &MapDef, wish: Vector3, jump: bool, dt: f32) {
        let res = map.step_move(
            self.pos,
            self.vel_y,
            self.grounded,
            wish,
            MOVE_SPEED,
            jump,
            dt,
            PLAYER_RADIUS,
        );
        self.pos = res.pos;
        self.vel_y = res.vel_y;
        self.grounded = res.grounded;
    }

    pub fn body_center(&self) -> Vector3 {
        Vector3::new(self.pos.x, self.pos.y + BODY_HEIGHT * 0.55, self.pos.z)
    }

    pub fn head_center(&self) -> Vector3 {
        Vector3::new(self.pos.x, self.pos.y + HEAD_CENTER_Y, self.pos.z)
    }
}

pub fn aim_dir(yaw: f32, pitch: f32) -> Vector3 {
    let cp = pitch.cos();
    Vector3::new(-yaw.sin() * cp, pitch.sin(), -yaw.cos() * cp)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResultRow {
    pub id: u32,
    pub name: String,
    pub score: i32,
    pub kills: u32,
    pub headshots: u32,
    pub shots: u32,
    pub hits: u32,
    pub damage: u32,
    pub best_streak: u32,
    pub accuracy: f32,
    pub hs_rate: f32,
}

pub fn make_results(players: &BTreeMap<u32, PlayerState>) -> Vec<ResultRow> {
    let mut rows: Vec<ResultRow> = players
        .values()
        .map(|p| ResultRow {
            id: p.id,
            name: p.name.clone(),
            score: p.stats.score,
            kills: p.stats.kills,
            headshots: p.stats.headshots,
            shots: p.stats.shots,
            hits: p.stats.hits,
            damage: p.stats.damage,
            best_streak: p.stats.best_streak,
            accuracy: p.stats.accuracy(),
            hs_rate: p.stats.hs_rate(),
        })
        .collect();
    rows.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(b.kills.cmp(&a.kills))
            .then(b.damage.cmp(&a.damage))
            .then(a.name.cmp(&b.name))
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{MapDef, MapId, ARENA_HALF};

    fn sandstone() -> MapDef {
        MapDef::from_id(MapId::Sandstone)
    }

    #[test]
    fn mode_registry_includes_unlimited_and_round_trips() {
        assert_eq!(Mode::ALL.len(), 5);
        assert_eq!(Mode::Unlimited.id(), 4);
        assert_eq!(Mode::from_id(4), Mode::Unlimited);
        assert_eq!(Mode::from_id(99), Mode::Arena);
        for (i, m) in Mode::ALL.iter().enumerate() {
            assert_eq!(m.id() as usize, i);
            assert_eq!(Mode::from_id(m.id()), *m);
            assert_eq!(parse_mode_key(m.key()), *m);
            assert!(!m.name().is_empty());
            assert!(!m.desc().is_empty());
            assert_eq!(m.endless(), *m == Mode::Unlimited);
        }
        assert_eq!(parse_mode_key("unlimited"), Mode::Unlimited);
        assert!(Mode::Unlimited.desc().contains("скорость"));
        assert!(Mode::Unlimited.desc().contains("размер"));
    }

    #[test]
    fn unlimited_multiplier_tables_default_to_one_and_label_nicely() {
        assert_eq!(UNLIM_SPEEDS[UNLIM_DEFAULT], 1.0);
        assert_eq!(UNLIM_SIZES[UNLIM_DEFAULT], 1.0);
        assert!(UNLIM_SPEEDS.windows(2).all(|w| w[0] < w[1]));
        assert!(UNLIM_SIZES.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(mult_label(0.5), "0.5×");
        assert_eq!(mult_label(0.75), "0.75×");
        assert_eq!(mult_label(1.0), "1×");
        assert_eq!(mult_label(1.5), "1.5×");
        assert_eq!(mult_label(3.0), "3×");
        assert_eq!(clamp_unlim_speed(99), UNLIM_SPEEDS.len() - 1);
        assert_eq!(clamp_unlim_size(99), UNLIM_SIZES.len() - 1);
    }

    #[test]
    fn unlimited_spawn_applies_speed_and_size_to_every_bot() {
        let map = sandstone();
        let spawn = map.player_spawns[0];
        for &(speed_mul, size_mul) in &[(0.5, 0.5), (1.5, 1.5), (3.0, 2.0)] {
            let mut rng = Rng::new(7);
            let enemies = spawn_enemies_tuned(Mode::Unlimited, &map, &mut rng, &[spawn], speed_mul, size_mul);
            assert_eq!(enemies.len(), UNLIM_COUNT);
            for e in &enemies {
                assert!(e.alive);
                assert_eq!(e.hp, MAX_HP);
                assert!((e.scale - size_mul).abs() < 1e-5, "scale {} != {}", e.scale, size_mul);
                assert!(e.speed >= 2.1 * speed_mul - 1e-4 && e.speed <= 3.4 * speed_mul + 1e-4);
                assert!((e.head_r() - HEAD_RADIUS * size_mul).abs() < 1e-5);
                assert!((e.body_r() - BODY_RADIUS * size_mul).abs() < 1e-5);
                assert!((e.body_height() - BODY_HEIGHT * size_mul).abs() < 1e-5);
                assert!(map.point_clear(e.pos.x, e.pos.z, 0.9), "spawn inside geometry");
            }
        }
    }

    #[test]
    fn unlimited_bots_roam_inside_arena_and_respawn_keeping_tuning() {
        let map = sandstone();
        let avoid = vec![map.player_spawns[0]];
        let mut rng = Rng::new(11);
        let mut enemies = spawn_enemies_tuned(Mode::Unlimited, &map, &mut rng, &avoid, 2.0, 1.5);
        let start: Vec<Vector3> = enemies.iter().map(|e| e.pos).collect();
        let mut moved = 0usize;
        let mut t = 0.0f32;
        for _ in 0..240 {
            t += 1.0 / 60.0;
            update_enemies(&mut enemies, Mode::Unlimited, &map, 1.0 / 60.0, t, &mut rng, &avoid);
        }
        for (e, s) in enemies.iter().zip(start.iter()) {
            assert!(e.pos.x.is_finite() && e.pos.z.is_finite());
            assert!(e.pos.x.abs() <= ARENA_HALF && e.pos.z.abs() <= ARENA_HALF);
            assert_eq!(e.pos.y, 0.0);
            assert_eq!(e.scale, 1.5);
            if (e.pos.x - s.x).hypot(e.pos.z - s.z) > 0.5 {
                moved += 1;
            }
        }
        assert!(moved >= enemies.len() / 2, "most bots should roam (moved {moved})");

        // Kill one with an explicit respawn delay; it must come back at its size/speed.
        let e = &mut enemies[0];
        let (scale, speed) = (e.scale, e.speed);
        mark_dead(e, Mode::Unlimited);
        assert!(!e.alive);
        assert!((e.respawn - 0.95).abs() < 1e-5, "unexpected respawn {}", e.respawn);
        update_enemies(&mut enemies, Mode::Unlimited, &map, 0.5, t, &mut rng, &avoid);
        assert!(!enemies[0].alive);
        update_enemies(&mut enemies, Mode::Unlimited, &map, 0.6, t, &mut rng, &avoid);
        assert!(enemies[0].alive);
        assert_eq!(enemies[0].scale, scale);
        assert_eq!(enemies[0].speed, speed);
        assert_eq!(enemies[0].hp, MAX_HP);
    }

    #[test]
    fn unlimited_scale_changes_hitboxes_and_return_grounded() {
        let map = sandstone();
        let mut rng = Rng::new(3);
        let avoid = vec![map.player_spawns[0]];
        let mut big = spawn_enemies_tuned(Mode::Unlimited, &map, &mut rng, &avoid, 1.0, 2.0);
        let e = &mut big[0];
        e.pos = Vector3::new(0.0, 0.0, 5.0);
        e.target = e.pos;
        // A horizontal shot at y = 1.7 reaches the 2x body capsule, but only the
        // head sphere of a normal-size bot.
        let dir = Vector3::new(0.0, 0.0, 1.0);
        let big_hit = raycast_enemies(&big[..1], Vector3::new(0.0, 1.7, 0.0), dir, 50.0).expect("big body hit");
        assert_eq!(big_hit.part, 0, "2x bot should be hit in the body");
        assert!((big_hit.t - 4.0).abs() < 1e-3, "t = {}", big_hit.t);

        let mut small = Enemy::blank(1);
        small.pos = Vector3::new(0.0, 0.0, 5.5);
        small.target = small.pos;
        small.scale = 0.5;
        let hit = raycast_enemies(&[small.clone()], Vector3::new(0.0, 1.7, 0.0), dir, 50.0);
        assert!(hit.is_none(), "0.5x bot top is below y = 1.7");

        // Aim at the scaled head directly.
        let head_y = HEAD_CENTER_Y * 2.0;
        let head_hit = raycast_enemies(
            &big[..1],
            Vector3::new(0.0, head_y, 0.0),
            dir,
            50.0,
        )
        .expect("head hit");
        assert_eq!(head_hit.part, 1);
        assert!(head_hit.t <= 5.0 - HEAD_RADIUS * 2.0 + 1e-3);

        // Half-size enemy head sits at y = 0.99: a shot at its centre hits the head.
        let small_head = Vector3::new(0.0, HEAD_CENTER_Y * 0.5, 5.5);
        let origin = Vector3::new(0.0, 0.99, 0.0);
        let d = (small_head - origin).normalized();
        let hit = raycast_enemies(&[small], origin, d, 50.0).expect("half-size head hit");
        assert_eq!(hit.part, 1);
    }
}
