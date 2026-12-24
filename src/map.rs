use godot::builtin::Vector3;

pub const ARENA_HALF: f32 = 36.0;
pub const EYE_HEIGHT: f32 = 1.65;
pub const PLAYER_RADIUS: f32 = 0.45;

#[derive(Clone, Debug)]
pub struct Obstacle {
    pub cx: f32,
    pub cz: f32,
    pub hx: f32,
    pub hz: f32,
    pub h: f32,
    /// 0 wall, 1 container, 2 crate, 3 barrier, 4 tower/pillar, 5 center core
    pub style: u8,
}

impl Obstacle {
    pub fn new(cx: f32, cz: f32, hx: f32, hz: f32, h: f32, style: u8) -> Self {
        Self { cx, cz, hx, hz, h, style }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lane {
    pub x: f32,
    pub z: f32,
    pub along_x: bool,
    pub amp: f32,
    pub speed: f32,
}

#[derive(Clone)]
pub struct MapDef {
    pub solids: Vec<Obstacle>,
    pub spawn_candidates: Vec<Vector3>,
    pub player_spawns: Vec<Vector3>,
    pub static_spawns: Vec<Vector3>,
    pub lanes: Vec<Lane>,
    pub micro_centers: Vec<Vector3>,
}

impl MapDef {
    pub fn new() -> Self {
        let mut solids: Vec<Obstacle> = Vec::new();
        // Central core block
        solids.push(Obstacle::new(0.0, 0.0, 4.0, 4.0, 2.4, 5));

        // Four pillars near the center
        for &sx in &[-1.0f32, 1.0] {
            for &sz in &[-1.0f32, 1.0] {
                solids.push(Obstacle::new(sx * 8.0, sz * 8.0, 1.1, 1.1, 4.2, 4));
            }
        }

        // Mid walls (rotationally symmetric)
        solids.push(Obstacle::new(-16.0, -9.0, 5.0, 0.6, 3.2, 0));
        solids.push(Obstacle::new(16.0, 9.0, 5.0, 0.6, 3.2, 0));
        solids.push(Obstacle::new(-16.0, 9.0, 0.6, 4.0, 3.2, 0));
        solids.push(Obstacle::new(16.0, -9.0, 0.6, 4.0, 3.2, 0));

        // Containers in the four outer corners
        solids.push(Obstacle::new(-24.0, -22.0, 3.5, 1.4, 2.6, 1));
        solids.push(Obstacle::new(24.0, 22.0, 3.5, 1.4, 2.6, 1));
        solids.push(Obstacle::new(-24.0, 22.0, 1.4, 3.5, 2.6, 1));
        solids.push(Obstacle::new(24.0, -22.0, 1.4, 3.5, 2.6, 1));

        // Corner towers
        for &sx in &[-1.0f32, 1.0] {
            for &sz in &[-1.0f32, 1.0] {
                solids.push(Obstacle::new(sx * 29.0, sz * 29.0, 3.0, 3.0, 5.0, 4));
            }
        }

        // Edge towers
        solids.push(Obstacle::new(0.0, 28.0, 2.2, 2.2, 4.8, 4));
        solids.push(Obstacle::new(0.0, -28.0, 2.2, 2.2, 4.8, 4));
        solids.push(Obstacle::new(28.0, 0.0, 2.2, 2.2, 4.8, 4));
        solids.push(Obstacle::new(-28.0, 0.0, 2.2, 2.2, 4.8, 4));

        // Low barriers around center
        for &sx in &[-1.0f32, 1.0] {
            for &sz in &[-1.0f32, 1.0] {
                solids.push(Obstacle::new(sx * 5.0, sz * 16.0, 2.4, 0.45, 1.2, 3));
                solids.push(Obstacle::new(sx * 16.0, sz * 5.0, 0.45, 2.4, 1.2, 3));
            }
        }

        // Crate clusters
        let crates: [(f32, f32, f32); 8] = [
            (-12.0, 21.0, 1.5), (-13.8, 21.7, 1.15), (12.0, -21.0, 1.5), (13.8, -21.7, 1.15),
            (21.0, 12.0, 1.5), (21.7, 13.8, 1.15), (-21.0, -12.0, 1.5), (-21.7, -13.8, 1.15),
        ];
        for (x, z, h) in crates {
            solids.push(Obstacle::new(x, z, 0.85, 0.85, h, 2));
        }
        // A few extra crates further out
        let crates2: [(f32, f32, f32); 6] = [
            (-6.0, -24.0, 1.4), (6.0, 24.0, 1.4), (24.0, -6.0, 1.4), (-24.0, 6.0, 1.4),
            (-30.0, -10.0, 1.7), (30.0, 10.0, 1.7),
        ];
        for (x, z, h) in crates2 {
            solids.push(Obstacle::new(x, z, 0.9, 0.9, h, 2));
        }

        let mut def = Self {
            solids,
            spawn_candidates: Vec::new(),
            player_spawns: vec![
                Vector3::new(-8.0, 0.0, 32.0),
                Vector3::new(8.0, 0.0, 32.0),
                Vector3::new(-15.0, 0.0, 32.5),
                Vector3::new(15.0, 0.0, 32.5),
                Vector3::new(-21.5, 0.0, 32.0),
                Vector3::new(21.5, 0.0, 32.0),
                Vector3::new(-11.5, 0.0, 34.2),
                Vector3::new(11.5, 0.0, 34.2),
            ],
            static_spawns: Vec::new(),
            lanes: Vec::new(),
            micro_centers: Vec::new(),
        };

        // Player spawns must be clear; fall back to (0, 31) if something overlaps.
        let fallback = Vector3::new(-8.0, 0.0, 32.0);
        for i in 0..def.player_spawns.len() {
            let sp = def.player_spawns[i];
            if !def.point_clear(sp.x, sp.z, 0.8) {
                def.player_spawns[i] = fallback;
            }
        }

        // Spawn candidates grid (step 2m)
        let mut z = -32.0f32;
        while z <= 32.0 {
            let mut x = -32.0f32;
            while x <= 32.0 {
                if def.clearance(x, z) >= 1.7 {
                    let mut ok = true;
                    for p in &def.player_spawns {
                        if (p.x - x).hypot(p.z - z) < 4.5 {
                            ok = false;
                        }
                    }
                    if ok {
                        def.spawn_candidates.push(Vector3::new(x, 0.0, z));
                    }
                }
                x += 2.0;
            }
            z += 2.0;
        }

        // Static target positions (curated, then filtered for clearance & spacing)
        let curated: [(f32, f32); 22] = [
            (0.0, 12.0), (0.0, -13.0), (-12.0, 8.0), (12.0, -8.0), (-12.0, -8.0), (12.0, 8.0),
            (-20.0, 0.0), (20.0, 0.0), (-6.0, 24.0), (6.0, -24.0), (6.0, 24.0), (-6.0, -24.0),
            (0.0, 20.0), (0.0, -20.0), (-28.0, 12.0), (28.0, -12.0), (-28.0, -12.0), (28.0, 12.0),
            (-14.0, 24.0), (14.0, -24.0), (14.0, 24.0), (-14.0, -24.0),
        ];
        for (x, z) in curated {
            if def.clearance(x, z) < 1.6 {
                continue;
            }
            let ok = def.static_spawns.iter().all(|p: &Vector3| (p.x - x).hypot(p.z - z) >= 4.6);
            if ok {
                def.static_spawns.push(Vector3::new(x, 0.0, z));
            }
        }
        // Fill up to 12 from spawn candidates if needed
        if def.static_spawns.len() < 12 {
            let cands = def.spawn_candidates.clone();
            for c in cands {
                if def.static_spawns.len() >= 12 {
                    break;
                }
                if def.static_spawns.iter().all(|p| (p.x - c.x).abs() + (p.z - c.z).abs() >= 5.0) {
                    def.static_spawns.push(c);
                }
            }
        }

        // Strafe lanes (curated, validated)
        let lane_defs: [(f32, f32, bool, f32, f32); 12] = [
            (0.0, 20.0, true, 5.0, 2.2),
            (0.0, 12.0, true, 6.5, 2.6),
            (0.0, -12.0, true, 6.5, 2.5),
            (0.0, -20.0, true, 5.0, 2.2),
            (12.0, 0.0, false, 4.4, 2.4),
            (-12.0, 0.0, false, 4.4, 2.4),
            (20.0, 0.0, false, 5.2, 2.1),
            (-20.0, 0.0, false, 5.2, 2.1),
            (12.0, 20.0, true, 3.0, 2.8),
            (-12.0, -20.0, true, 3.0, 2.8),
            (-20.0, -12.0, false, 2.2, 2.6),
            (20.0, 12.0, false, 2.2, 2.6),
        ];
        for (x, z, along_x, amp, speed) in lane_defs {
            let mut ok = true;
            let steps = 12;
            for i in 0..=steps {
                let t = -amp + 2.0 * amp * (i as f32 / steps as f32);
                let (px, pz) = if along_x { (x + t, z) } else { (x, z + t) };
                if !def.point_clear(px, pz, 1.1) {
                    ok = false;
                    break;
                }
            }
            if def.point_clear(x, z, 1.1) {
                // keep even if partial? only keep fully clear lanes
                let _ = ok;
            }
            if ok {
                def.lanes.push(Lane { x, z, along_x, amp, speed });
            }
        }

        // Micro centers
        let micro_defs: [(f32, f32); 16] = [
            (5.5, 5.5), (-5.5, 5.5), (5.5, -5.5), (-5.5, -5.5),
            (10.5, 0.0), (-10.5, 0.0), (0.0, 10.5), (0.0, -10.5),
            (11.5, 11.5), (-11.5, 11.5), (11.5, -11.5), (-11.5, -11.5),
            (5.6, 10.6), (-5.6, -10.6), (-10.6, 5.6), (10.6, -5.6),
        ];
        for (x, z) in micro_defs {
            if def.point_clear(x, z, 1.45) {
                def.micro_centers.push(Vector3::new(x, 0.0, z));
            }
        }
        // Fallback so there are always at least a few micro positions
        if def.micro_centers.len() < 4 {
            def.micro_centers.push(Vector3::new(5.5, 0.0, 5.5));
            def.micro_centers.push(Vector3::new(-5.5, 0.0, 5.5));
            def.micro_centers.push(Vector3::new(5.5, 0.0, -5.5));
            def.micro_centers.push(Vector3::new(-5.5, 0.0, -5.5));
        }
        if def.lanes.is_empty() {
            def.lanes.push(Lane { x: 0.0, z: 20.0, along_x: true, amp: 0.0, speed: 0.0 });
        }
        if def.static_spawns.is_empty() {
            def.static_spawns.push(Vector3::new(0.0, 0.0, 12.0));
        }
        if def.spawn_candidates.is_empty() {
            def.spawn_candidates.push(Vector3::new(0.0, 0.0, 20.0));
        }
        def
    }

    /// Distance from point (x,z) to the closest obstacle surface (0 if inside).
    pub fn clearance(&self, x: f32, z: f32) -> f32 {
        let mut best = f32::MAX;
        for o in &self.solids {
            let dx = (x - o.cx).abs() - o.hx;
            let dz = (z - o.cz).abs() - o.hz;
            let d = if dx > 0.0 && dz > 0.0 {
                dx.hypot(dz)
            } else {
                dx.max(dz).max(0.0)
            };
            if d < best {
                best = d;
            }
        }
        best
    }

    pub fn point_clear(&self, x: f32, z: f32, r: f32) -> bool {
        let limit = ARENA_HALF - r - 0.05;
        x.abs() <= limit && z.abs() <= limit && self.clearance(x, z) >= r
    }

    /// Pushes a circle at `pos` (x,z used) out of all solid boxes and keeps it inside the arena.
    pub fn resolve_circle(&self, pos: Vector3, radius: f32) -> Vector3 {
        let mut x = pos.x;
        let mut z = pos.z;
        let limit = ARENA_HALF - radius - 0.02;
        for _pass in 0..3 {
            x = x.clamp(-limit, limit);
            z = z.clamp(-limit, limit);
            for o in &self.solids {
                let minx = o.cx - o.hx;
                let maxx = o.cx + o.hx;
                let minz = o.cz - o.hz;
                let maxz = o.cz + o.hz;
                let cx = x.clamp(minx, maxx);
                let cz = z.clamp(minz, maxz);
                let dx = x - cx;
                let dz = z - cz;
                let d2 = dx * dx + dz * dz;
                if d2 < radius * radius {
                    if d2 > 1e-9 {
                        let d = d2.sqrt();
                        let push = radius - d;
                        x += dx / d * push;
                        z += dz / d * push;
                    } else {
                        // Center is inside the box: push toward the nearest face.
                        let dl = x - minx;
                        let dr = maxx - x;
                        let dt = z - minz;
                        let db = maxz - z;
                        let m = dl.min(dr).min(dt).min(db);
                        if m == dl {
                            x = minx - radius;
                        } else if m == dr {
                            x = maxx + radius;
                        } else if m == dt {
                            z = minz - radius;
                        } else {
                            z = maxz + radius;
                        }
                    }
                }
            }
        }
        x = x.clamp(-limit, limit);
        z = z.clamp(-limit, limit);
        Vector3::new(x, pos.y, z)
    }

    /// Moves a circle with substeps and resolves collisions. Returns new position and actual displacement length.
    pub fn move_circle(&self, pos: Vector3, delta: Vector3, radius: f32) -> (Vector3, f32) {
        let dist = delta.length() as f32;
        let steps = ((dist / 0.22).ceil() as i32).clamp(1, 24);
        let mut cur = pos;
        let step = delta / steps as f32;
        for _ in 0..steps {
            let next = Vector3::new(cur.x + step.x, cur.y, cur.z + step.z);
            cur = self.resolve_circle(next, radius);
        }
        let moved = ((cur.x - pos.x).powi(2) + (cur.z - pos.z).powi(2)).sqrt();
        (cur, moved)
    }

    /// Nearest wall hit distance along a unit ray, up to max_t. Ignores obstacles behind origin.
    pub fn raycast(&self, origin: Vector3, dir: Vector3, max_t: f32) -> f32 {
        let mut best = max_t;
        for o in &self.solids {
            let bmin = [o.cx - o.hx, 0.0, o.cz - o.hz];
            let bmax = [o.cx + o.hx, o.h, o.cz + o.hz];
            let org = [origin.x, origin.y, origin.z];
            let d = [dir.x, dir.y, dir.z];
            let mut tmin = 0.0f32;
            let mut tmax = best;
            let mut hit = true;
            for a in 0..3 {
                if d[a].abs() < 1e-8 {
                    if org[a] < bmin[a] || org[a] > bmax[a] {
                        hit = false;
                        break;
                    }
                } else {
                    let mut t1 = (bmin[a] - org[a]) / d[a];
                    let mut t2 = (bmax[a] - org[a]) / d[a];
                    if t1 > t2 {
                        std::mem::swap(&mut t1, &mut t2);
                    }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && tmin >= 0.0 && tmin < best {
                // If origin is inside the box, treat it as a hit at t=0
                best = tmin;
            }
        }
        best
    }
}

/// Ray-sphere intersection. Returns nearest positive t or None.
pub fn ray_sphere(origin: Vector3, dir: Vector3, center: Vector3, radius: f32) -> Option<f32> {
    let ox = origin.x - center.x;
    let oy = origin.y - center.y;
    let oz = origin.z - center.z;
    let b = ox * dir.x + oy * dir.y + oz * dir.z;
    let c = ox * ox + oy * oy + oz * oz - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let t1 = -b - sq;
    let t2 = -b + sq;
    if t1 >= 0.0 {
        Some(t1)
    } else if t2 >= 0.0 {
        Some(t2)
    } else {
        None
    }
}

/// Line of sight check between two points using the map obstacles.
pub fn has_los(map: &MapDef, from: Vector3, to: Vector3) -> bool {
    let d = to - from;
    let dist = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    if dist < 0.001 {
        return true;
    }
    let dir = Vector3::new(d.x / dist, d.y / dist, d.z / dist);
    let t = map.raycast(from, dir, dist - 0.25);
    t >= dist - 0.25
}
