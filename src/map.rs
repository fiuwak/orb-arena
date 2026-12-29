use godot::builtin::Vector3;

pub const ARENA_HALF: f32 = 36.0;
pub const EYE_HEIGHT: f32 = 1.65;
/// Camera height while fully crouched (CTRL / C).
pub const CROUCH_EYE_HEIGHT: f32 = 1.05;
pub const PLAYER_RADIUS: f32 = 0.45;

/// Player movement constants shared by solo, host and client input physics.
pub const MOVE_SPEED: f32 = 6.3;
/// Crouch-walk speed: slower and quieter, smaller hitbox and eye height.
pub const CROUCH_SPEED: f32 = 3.2;
/// Maximum ledge height that can be climbed simply by walking into it.
pub const STEP_UP: f32 = 0.68;
pub const JUMP_SPEED: f32 = 7.0;
pub const GRAVITY: f32 = 20.0;
pub const MAX_FALL_SPEED: f32 = 30.0;

// ================================================================== map registry

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MapId {
    Sandstone,
    FrostPort,
    Foundry,
    SkyGarden,
    OldArena,
    Dust2,
}

impl MapId {
    pub const ALL: [MapId; 6] = [
        MapId::Sandstone,
        MapId::FrostPort,
        MapId::Foundry,
        MapId::SkyGarden,
        MapId::OldArena,
        MapId::Dust2,
    ];

    pub fn id(self) -> u8 {
        match self {
            MapId::Sandstone => 0,
            MapId::FrostPort => 1,
            MapId::Foundry => 2,
            MapId::SkyGarden => 3,
            MapId::OldArena => 4,
            MapId::Dust2 => 5,
        }
    }

    pub fn from_id(v: u8) -> MapId {
        match v {
            1 => MapId::FrostPort,
            2 => MapId::Foundry,
            3 => MapId::SkyGarden,
            4 => MapId::OldArena,
            5 => MapId::Dust2,
            _ => MapId::Sandstone,
        }
    }

    pub fn from_key(s: &str) -> MapId {
        match s.trim().to_ascii_lowercase().as_str() {
            "frost_port" | "frost" | "port" | "1" => MapId::FrostPort,
            "foundry" | "2" => MapId::Foundry,
            "sky_garden" | "garden" | "sky" | "3" => MapId::SkyGarden,
            "old_arena" | "old" | "classic" | "orb_arena" | "arena" | "4" => MapId::OldArena,
            "dust2" | "dust_2" | "d2" | "5" => MapId::Dust2,
            _ => MapId::Sandstone,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            MapId::Sandstone => "sandstone",
            MapId::FrostPort => "frost_port",
            MapId::Foundry => "foundry",
            MapId::SkyGarden => "sky_garden",
            MapId::OldArena => "old_arena",
            MapId::Dust2 => "dust2",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            MapId::Sandstone => "SANDSTONE",
            MapId::FrostPort => "FROST PORT",
            MapId::Foundry => "FOUNDRY",
            MapId::SkyGarden => "SKY GARDEN",
            MapId::OldArena => "OLD ARENA",
            MapId::Dust2 => "DUST2",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            MapId::Sandstone => "Sandstone: Long A, туннели B, мост и плато",
            MapId::FrostPort => "Ледовый порт: доки, краны, платформа",
            MapId::Foundry => "Литейный цех: корпуса, конвейеры, печь",
            MapId::SkyGarden => "Небесный сад: террасы, колонны и сцена",
            MapId::OldArena => "Оригинал: ядро, колонны, контейнеры",
            MapId::Dust2 => "Классика CS: Long A, Mid с xbox, Catwalk, туннели B",
        }
    }
}

// ================================================================== geometry data

#[derive(Clone, Debug)]
pub struct Obstacle {
    pub cx: f32,
    pub cz: f32,
    pub hx: f32,
    pub hz: f32,
    pub h: f32,
    /// 0 wall, 1 container, 2 crate, 3 barrier, 4 tower/pillar, 5 center core,
    /// 6 raised platform, 7 building
    pub style: u8,
}

impl Obstacle {
    pub fn new(cx: f32, cz: f32, hx: f32, hz: f32, h: f32, style: u8) -> Self {
        Self { cx, cz, hx, hz, h, style }
    }

    pub fn from_rect(x0: f32, x1: f32, z0: f32, z1: f32, h: f32, style: u8) -> Self {
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (z0, z1) = if z0 <= z1 { (z0, z1) } else { (z1, z0) };
        Self {
            cx: (x0 + x1) * 0.5,
            cz: (z0 + z1) * 0.5,
            hx: (x1 - x0) * 0.5,
            hz: (z1 - z0) * 0.5,
            h,
            style,
        }
    }

    pub fn min_x(&self) -> f32 {
        self.cx - self.hx
    }

    pub fn max_x(&self) -> f32 {
        self.cx + self.hx
    }

    pub fn min_z(&self) -> f32 {
        self.cz - self.hz
    }

    pub fn max_z(&self) -> f32 {
        self.cz + self.hz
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
    pub id: MapId,
    pub solids: Vec<Obstacle>,
    pub spawn_candidates: Vec<Vector3>,
    pub player_spawns: Vec<Vector3>,
    pub static_spawns: Vec<Vector3>,
    pub lanes: Vec<Lane>,
    pub micro_centers: Vec<Vector3>,
}

struct MapBuilder {
    solids: Vec<Obstacle>,
    spawns: Vec<(f32, f32)>,
    static_defs: Vec<(f32, f32)>,
    lanes: Vec<Lane>,
    micro_defs: Vec<(f32, f32)>,
}

impl MapBuilder {
    fn new() -> Self {
        Self {
            solids: Vec::new(),
            spawns: Vec::new(),
            static_defs: Vec::new(),
            lanes: Vec::new(),
            micro_defs: Vec::new(),
        }
    }

    fn r(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, h: f32, style: u8) {
        self.solids.push(Obstacle::from_rect(x0, x1, z0, z1, h, style));
    }

    fn c(&mut self, x: f32, z: f32, hs: f32, h: f32) {
        self.r(x - hs, x + hs, z - hs, z + hs, h, 2);
    }

    fn wall(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, h: f32) {
        self.r(x0, x1, z0, z1, h, 0);
    }

    fn plat(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, h: f32) {
        self.r(x0, x1, z0, z1, h, 6);
    }

    fn building(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, h: f32) {
        self.r(x0, x1, z0, z1, h, 7);
    }

    fn cont(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, h: f32) {
        self.r(x0, x1, z0, z1, h, 1);
    }
}

// ================================================================== map builders

/// Standoff 2 "Sandstone" rework: tight Long/Tunnel doors, a mid gate and
/// raised bridge, CT catwalks and two 0.5 m site plateaus with corner towers.
fn build_sandstone() -> MapBuilder {
    let mut m = MapBuilder::new();

    // Mid-flanking blocks (split heights break the roofline).
    m.building(6.0, 15.0, -2.0, 14.0, 5.2);
    m.building(15.0, 24.0, -2.0, 14.0, 4.7);
    m.building(-15.0, -6.0, -2.0, 14.0, 5.2);
    m.building(-24.0, -15.0, -2.0, 14.0, 4.7);

    // Outer Long (east) and Tunnel (west) walls.
    m.building(30.0, 35.6, -10.0, 15.0, 4.4);
    m.building(-35.6, -30.0, -10.0, 15.0, 4.4);

    // Houses framing CT mid.
    m.building(6.0, 13.0, -25.0, -6.0, 5.0);
    m.building(-13.0, -6.0, -25.0, -6.0, 5.0);

    // Long door (east) and tunnel door (west): 2.6 m gap at x = +/-27.
    m.wall(24.0, 25.7, 15.0, 15.8, 4.4);
    m.wall(28.3, 35.6, 15.0, 15.8, 4.4);
    m.wall(-35.6, -28.3, 15.0, 15.8, 4.4);
    m.wall(-25.7, -24.0, 15.0, 15.8, 4.4);

    // Mid gate narrowing the corridor to a 5.2 m gap.
    m.wall(-6.0, -2.6, 5.2, 6.0, 4.2);
    m.wall(2.6, 6.0, 5.2, 6.0, 4.2);

    // Raised mid bridge, two CT catwalks, A/B plateaus.
    m.plat(-2.0, 2.0, -2.0, 2.0, 0.60);
    m.plat(6.0, 13.0, -6.0, -2.0, 0.45);
    m.plat(-13.0, -6.0, -6.0, -2.0, 0.45);
    m.plat(22.0, 33.0, -33.0, -24.5, 0.50);
    m.plat(-33.0, -22.0, -33.0, -24.5, 0.50);

    // Site towers.
    m.r(26.0, 28.2, -30.8, -28.6, 4.4, 4);
    m.r(-28.2, -26.0, -30.8, -28.6, 4.4, 4);

    // A site cover.
    m.c(17.5, -17.5, 1.0, 1.6);
    m.c(20.0, -22.0, 0.9, 1.45);
    m.c(28.5, -18.0, 1.1, 1.7);
    m.c(31.5, -14.0, 0.9, 1.3);
    m.c(16.0, -29.5, 0.9, 1.5);
    m.c(26.0, -13.0, 0.9, 1.35);
    m.r(17.0, 20.5, -12.0, -11.2, 1.15, 3);

    // B site cover (mirrored).
    m.c(-17.5, -17.5, 1.0, 1.6);
    m.c(-20.0, -22.0, 0.9, 1.45);
    m.c(-28.5, -18.0, 1.1, 1.7);
    m.c(-31.5, -14.0, 0.9, 1.3);
    m.c(-16.0, -29.5, 0.9, 1.5);
    m.c(-26.0, -13.0, 0.9, 1.35);
    m.r(-20.5, -17.0, -12.0, -11.2, 1.15, 3);

    // Long & Tunnel cover.
    m.c(24.9, 6.0, 0.7, 1.25);
    m.c(29.2, 0.0, 0.7, 1.25);
    m.c(27.0, -6.5, 0.8, 1.3);
    m.c(-24.9, 6.0, 0.7, 1.25);
    m.c(-29.2, 0.0, 0.7, 1.25);
    m.c(-27.0, -6.5, 0.8, 1.3);

    // Mid & CT cover.
    m.c(-4.2, 11.5, 0.8, 1.3);
    m.c(4.0, 10.0, 0.8, 1.35);
    m.c(-3.8, -10.5, 0.7, 1.2);
    m.c(-5.0, -31.5, 0.8, 1.35);
    m.c(5.0, -31.5, 0.8, 1.35);

    // T spawn cover.
    m.c(0.0, 24.0, 0.9, 1.4);
    m.c(-6.5, 30.5, 0.8, 1.25);
    m.c(6.5, 31.0, 0.8, 1.25);
    m.c(-16.0, 24.0, 0.9, 1.4);
    m.c(16.0, 24.0, 0.9, 1.4);
    m.c(12.5, 29.0, 0.8, 1.2);

    m.spawns = vec![
        (-8.0, -32.0), (-3.0, -33.4), (2.5, -33.6), (8.0, -32.2),
        (-10.0, -28.5), (10.0, -28.5), (-4.0, -27.5), (4.0, -27.5),
        (-10.0, 32.5), (-4.5, 33.4), (1.0, 32.8), (6.5, 33.6),
        (11.5, 31.5), (-14.0, 29.0), (14.5, 29.5), (-2.0, 27.0),
    ];
    m.static_defs = vec![
        (0.0, 21.0), (0.0, 12.5), (0.0, 8.0), (0.0, -4.0), (0.0, -14.0), (0.0, -22.0), (0.0, -30.5),
        (27.0, 11.0), (27.0, 2.5), (27.0, -4.0),
        (-27.0, 11.0), (-27.0, 2.5), (-27.0, -4.0),
        (15.5, -13.5), (-15.5, -13.5), (23.0, -20.0),
    ];
    m.lanes = vec![
        Lane { x: 0.0, z: 9.0, along_x: false, amp: 3.5, speed: 2.5 },
        Lane { x: 0.0, z: -14.0, along_x: false, amp: 5.5, speed: 2.4 },
        Lane { x: 0.0, z: 28.5, along_x: true, amp: 7.0, speed: 2.5 },
        Lane { x: 0.0, z: 21.5, along_x: true, amp: 7.0, speed: 2.5 },
        Lane { x: 27.0, z: 20.0, along_x: false, amp: 4.5, speed: 2.4 },
        Lane { x: 27.0, z: 4.0, along_x: false, amp: 8.0, speed: 2.4 },
        Lane { x: -27.0, z: 20.0, along_x: false, amp: 4.5, speed: 2.4 },
        Lane { x: -27.0, z: 4.0, along_x: false, amp: 8.0, speed: 2.4 },
        Lane { x: 19.5, z: -15.0, along_x: true, amp: 4.5, speed: 2.5 },
        Lane { x: -19.5, z: -15.0, along_x: true, amp: 4.5, speed: 2.5 },
        Lane { x: 20.0, z: -28.0, along_x: false, amp: 4.0, speed: 2.4 },
        Lane { x: -20.0, z: -28.0, along_x: false, amp: 4.0, speed: 2.4 },
        Lane { x: 0.0, z: -29.5, along_x: true, amp: 6.0, speed: 2.3 },
    ];
    m.micro_defs = vec![
        (0.0, 18.0), (0.0, 13.0), (0.0, 3.5), (0.0, -12.0), (0.0, -26.0),
        (20.0, -17.0), (-20.0, -17.0), (26.0, -10.5), (-26.0, -10.5),
        (32.0, -18.0), (-32.0, -18.0), (20.0, 27.0), (-20.0, 27.0),
    ];
    m
}

/// Dust2-inspired layout: T spawn south, CT spawn north, Long A to the east,
/// Tunnels B to the west, mid with xbox, mid doors and a catwalk toward A.
fn build_dust2() -> MapBuilder {
    let mut m = MapBuilder::new();

    // Mid-flanking blocks separating mid from Long / Tunnels.
    m.building(4.8, 23.5, 4.0, 16.0, 5.0);
    m.building(4.8, 23.5, -8.0, 4.0, 5.4);
    m.building(-23.5, -4.8, 4.0, 16.0, 4.8);
    m.building(-23.5, -4.8, -8.0, 4.0, 5.3);

    // Outer Long / Tunnel walls.
    m.building(32.0, 35.6, -11.0, 16.0, 4.6);
    m.building(-35.6, -32.0, -11.0, 16.0, 4.6);

    // CT short house and B window house.
    m.building(4.8, 12.0, -25.5, -12.5, 5.0);
    m.building(-13.5, -4.8, -25.5, -12.5, 5.0);

    // Mid doors (z = -0.3..-1.1), 3.2 m gap.
    m.wall(-4.8, -1.6, -1.1, -0.3, 4.0);
    m.wall(1.6, 4.8, -1.1, -0.3, 4.0);

    // Long doors (east) and tunnel doors (west), 3.4 m gap.
    m.wall(23.5, 27.1, 17.0, 17.8, 4.4);
    m.wall(30.5, 35.6, 17.0, 17.8, 4.4);
    m.wall(-27.1, -23.5, 17.0, 17.8, 4.4);
    m.wall(-35.6, -30.5, 17.0, 17.8, 4.4);

    // Catwalk toward A, A and B site plateaus.
    m.plat(4.8, 13.5, -12.5, -8.0, 0.45);
    m.plat(28.5, 34.6, -21.5, -16.5, 0.35);
    m.plat(-34.6, -28.5, -21.5, -16.5, 0.35);

    // T spawn cover.
    m.c(0.0, 26.0, 0.9, 1.4);
    m.c(-6.0, 29.5, 0.8, 1.3);
    m.c(8.0, 28.0, 0.9, 1.45);
    m.c(14.5, 24.0, 0.8, 1.25);
    m.c(-13.0, 24.5, 0.8, 1.25);

    // Mid: xbox and a door-side crate.
    m.c(-2.6, 9.0, 0.8, 1.3);
    m.c(2.4, 12.0, 0.7, 1.2);

    // A site cover.
    m.c(24.5, -20.0, 1.1, 1.6);
    m.c(26.9, -20.6, 0.9, 1.4);
    m.c(19.0, -27.5, 1.0, 1.5);
    m.c(30.5, -28.5, 1.2, 1.8);

    // B site cover.
    m.c(-24.5, -20.0, 1.1, 1.6);
    m.c(-27.0, -20.8, 0.9, 1.4);
    m.c(-19.0, -27.5, 1.0, 1.5);
    m.c(-30.5, -28.5, 1.2, 1.8);

    // Barriers and corner towers.
    m.r(15.0, 18.5, -18.0, -17.2, 1.15, 3);
    m.r(-24.0, -21.0, -14.2, -13.4, 1.2, 3);
    m.r(15.0, 17.2, -32.5, -30.3, 4.2, 4);
    m.r(-17.2, -15.0, -32.5, -30.3, 4.2, 4);

    m.spawns = vec![
        (-10.5, -30.5), (-5.5, -32.8), (0.0, -33.2), (5.5, -32.8),
        (10.5, -30.5), (-8.0, -27.0), (8.0, -27.0), (0.0, -28.5),
        (-11.5, 32.0), (-6.0, 33.2), (0.0, 32.5), (6.0, 33.0),
        (12.0, 31.5), (-16.0, 29.5), (17.5, 29.0), (21.5, 27.0),
    ];
    m.static_defs = vec![
        (0.0, 14.0), (0.0, 4.5), (0.0, -6.0), (0.0, -15.0), (0.0, -22.0), (0.0, -31.0),
        (28.8, 21.5), (28.8, 13.5), (28.8, 6.0), (28.8, -2.0), (28.8, -9.5),
        (-28.8, 21.5), (-28.8, 13.0), (-28.8, 5.0), (-28.8, -3.5), (-28.8, -9.5),
        (15.0, -14.5), (20.0, -23.0), (26.0, -25.5), (31.5, -14.5), (19.5, -31.0), (10.5, -29.0),
        (-17.0, -15.0), (-20.0, -23.0), (-26.0, -25.5), (-31.5, -23.5), (-31.5, -14.5), (-19.5, -31.0), (-10.5, -29.0),
    ];
    m.lanes = vec![
        Lane { x: 28.8, z: 9.0, along_x: false, amp: 6.5, speed: 2.4 },
        Lane { x: -28.8, z: 9.0, along_x: false, amp: 6.5, speed: 2.4 },
        Lane { x: 0.0, z: 9.5, along_x: false, amp: 5.5, speed: 2.6 },
        Lane { x: 0.0, z: -15.0, along_x: false, amp: 6.0, speed: 2.4 },
        Lane { x: 0.0, z: 23.0, along_x: true, amp: 7.0, speed: 2.5 },
        Lane { x: 21.0, z: -21.0, along_x: false, amp: 5.0, speed: 2.5 },
        Lane { x: 26.0, z: -24.0, along_x: true, amp: 5.0, speed: 2.5 },
        Lane { x: -21.0, z: -21.0, along_x: false, amp: 5.0, speed: 2.5 },
        Lane { x: -26.0, z: -24.0, along_x: true, amp: 5.0, speed: 2.5 },
        Lane { x: 0.0, z: -30.0, along_x: true, amp: 7.0, speed: 2.3 },
    ];
    m.micro_defs = vec![
        (0.0, 18.2), (0.0, 6.5), (0.0, -4.5), (0.0, -12.0), (0.0, -18.5), (0.0, 22.0),
        (15.0, -10.5), (24.5, -14.0), (21.0, -24.5), (26.0, -31.0),
        (28.8, 11.0), (28.8, -3.0), (-28.8, 10.5), (-28.8, -2.0),
        (-26.5, -14.5), (-26.0, -31.0), (-10.0, -31.5), (10.0, 21.5),
    ];
    m
}

fn build_frost_port() -> MapBuilder {
    let mut m = MapBuilder::new();

    // Docks + north pier (step 0.30).
    m.plat(-35.5, -26.0, -32.0, 18.0, 0.30);
    m.plat(26.0, 35.5, -32.0, 18.0, 0.30);
    m.plat(-12.0, 12.0, -35.5, -27.0, 0.30);

    // Central platform + steps (0.60 / 0.30).
    m.plat(-7.0, 7.0, -10.0, 2.0, 0.60);
    m.plat(-3.0, 3.0, -12.0, -10.0, 0.30);
    m.plat(-3.0, 3.0, 2.0, 4.0, 0.30);

    // Central crates + mast.
    m.c(-4.2, -6.8, 0.8, 1.55);
    m.c(4.2, -0.8, 0.8, 1.70);
    m.r(-0.7, 0.7, -4.9, -3.5, 4.0, 4);

    // Dock containers + step crates.
    for zc in [-20.0f32, -8.0, 2.0] {
        m.cont(-34.5, -29.5, zc - 2.0, zc + 2.0, 2.4);
        m.c(-28.3, zc + 2.7, 0.7, 1.25);
        m.c(28.3, zc + 2.7, 0.7, 1.25);
        m.cont(29.5, 34.5, zc - 2.0, zc + 2.0, 2.4);
    }

    // South containers + crates.
    m.cont(-20.0, -16.0, 18.0, 30.0, 2.4);
    m.cont(16.0, 20.0, 18.0, 30.0, 2.4);
    m.c(-14.5, 22.0, 0.7, 1.25);
    m.c(14.5, 22.0, 0.7, 1.25);

    // Yard cover.
    m.c(-15.0, -12.0, 0.75, 1.3);
    m.c(15.0, -12.0, 0.75, 1.3);
    m.c(-15.0, 8.0, 0.75, 1.3);
    m.c(15.0, 8.0, 0.75, 1.3);
    m.c(-12.0, 25.0, 0.7, 1.3);
    m.c(12.0, 25.0, 0.7, 1.3);

    // North pier cover.
    m.c(-8.0, -31.5, 0.8, 1.45);
    m.c(8.0, -31.5, 0.8, 1.45);
    m.c(0.0, -31.0, 0.8, 1.45);
    m.r(-1.0, 1.0, -34.4, -32.6, 4.4, 4); // crane/light tower

    m.spawns = vec![
        (-20.0, -25.5), (-11.0, -24.5), (-4.0, -25.0), (3.0, -24.2), (10.0, -24.8),
        (20.0, -25.5), (-20.0, -16.5), (20.0, -16.5),
        (-10.0, 31.5), (-5.0, 32.5), (0.0, 31.0), (5.0, 32.6), (10.0, 31.2),
        (-23.0, 30.0), (23.0, 30.0), (-24.5, 23.5), (24.5, 23.5),
    ];
    m.static_defs = vec![
        (0.0, -19.0), (-18.0, 0.0), (18.0, 0.0), (0.0, 12.0), (-23.0, 6.0), (23.0, 6.0),
        (-21.0, -14.0), (21.0, -14.0), (-23.0, 26.0), (23.0, 27.0), (0.0, 27.0),
        (-10.0, 17.0), (10.0, 17.0), (-31.0, 26.0), (31.0, 26.0),
    ];
    m.lanes = vec![
        Lane { x: -22.5, z: 4.0, along_x: false, amp: 8.0, speed: 2.4 },
        Lane { x: 22.5, z: 4.0, along_x: false, amp: 8.0, speed: 2.4 },
        Lane { x: 0.0, z: 23.0, along_x: true, amp: 8.0, speed: 2.3 },
        Lane { x: 0.0, z: -18.5, along_x: true, amp: 9.0, speed: 2.4 },
        Lane { x: 0.0, z: 11.0, along_x: true, amp: 9.0, speed: 2.7 },
        Lane { x: -11.0, z: -13.5, along_x: false, amp: 3.5, speed: 2.8 },
        Lane { x: 11.0, z: -13.5, along_x: false, amp: 3.5, speed: 2.8 },
        Lane { x: 0.0, z: 33.2, along_x: true, amp: 13.0, speed: 2.2 },
    ];
    m.micro_defs = vec![
        (0.0, -19.0), (-19.0, -2.0), (19.0, -2.0), (-19.0, 11.0), (19.0, 11.0), (0.0, 9.0),
        (-10.0, 16.0), (10.0, 16.0), (-10.0, -16.0), (10.0, -16.0), (-23.0, 25.0), (23.0, 25.0),
        (0.0, 26.0), (-33.0, 25.0), (33.0, 25.0), (0.0, 13.5),
    ];
    m
}

fn build_foundry() -> MapBuilder {
    let mut m = MapBuilder::new();

    // Four corner blocks.
    m.building(-29.0, -18.0, -28.0, -14.0, 5.0);
    m.building(18.0, 29.0, -28.0, -14.0, 5.0);
    m.building(-29.0, -18.0, 14.0, 28.0, 5.0);
    m.building(18.0, 29.0, 14.0, 28.0, 5.0);

    // Center furnace.
    m.r(-3.2, 3.2, -3.2, 3.2, 4.0, 5);

    // North & south decks 0.60 with side steps 0.30.
    m.plat(-10.0, 10.0, -27.5, -23.0, 0.60);
    m.plat(-12.5, -10.0, -26.5, -24.0, 0.30);
    m.plat(10.0, 12.5, -26.5, -24.0, 0.30);
    m.c(-5.5, -25.2, 0.8, 1.65);
    m.c(5.0, -25.5, 0.8, 1.55);

    m.plat(-10.0, 10.0, 23.0, 27.5, 0.60);
    m.plat(-12.5, -10.0, 24.0, 26.5, 0.30);
    m.plat(10.0, 12.5, 24.0, 26.5, 0.30);
    m.c(-5.5, 25.2, 0.8, 1.65);
    m.c(5.0, 25.5, 0.8, 1.55);

    // Conveyor decks west/east.
    m.plat(-10.5, -6.5, -2.2, 2.2, 0.60);
    m.plat(-12.5, -10.5, -1.5, 1.5, 0.30);
    m.plat(6.5, 10.5, -2.2, 2.2, 0.60);
    m.plat(10.5, 12.5, -1.5, 1.5, 0.30);

    // Inner ring crates.
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.c(sx * 7.5, sz * 7.5, 0.85, 1.3);
        }
    }

    // Side loading bays 0.30 + crates.
    m.plat(29.5, 35.5, -26.0, -18.0, 0.30);
    m.c(32.5, -22.0, 0.8, 1.45);
    m.plat(29.5, 35.5, 18.0, 26.0, 0.30);
    m.c(32.5, 22.0, 0.8, 1.45);
    m.plat(-35.5, -29.5, -26.0, -18.0, 0.30);
    m.c(-32.5, -22.0, 0.8, 1.45);
    m.plat(-35.5, -29.5, 18.0, 26.0, 0.30);
    m.c(-32.5, 22.0, 0.8, 1.45);

    // Side containers + crates.
    m.cont(-35.5, -33.0, -8.0, 4.0, 2.5);
    m.cont(33.0, 35.5, -8.0, 4.0, 2.5);
    m.c(-32.2, 5.4, 0.8, 1.25);
    m.c(32.2, 5.4, 0.8, 1.25);

    m.spawns = vec![
        (-30.5, -31.0), (-24.0, -32.4), (-16.0, -31.5), (-8.0, -32.8), (0.0, -31.6),
        (8.0, -32.9), (16.0, -31.5), (24.0, -32.4), (30.5, -31.0),
        (-30.5, 31.0), (-24.0, 32.2), (-16.0, 32.8), (-8.0, 31.4), (0.0, 32.6),
        (8.0, 31.2), (16.0, 32.8), (24.0, 32.0), (30.5, 31.0),
    ];
    m.static_defs = vec![
        (-14.7, 0.0), (14.7, 0.0), (0.0, 15.5), (0.0, -15.5), (14.7, 10.0), (-14.7, -10.0),
        (-14.7, 10.0), (14.7, -10.0), (0.0, 20.0), (0.0, -20.0), (-22.0, 0.0), (22.0, 0.0),
        (-22.0, 8.0), (22.0, -8.0), (-8.0, -31.5), (8.0, 31.5),
    ];
    m.lanes = vec![
        Lane { x: 15.0, z: 0.0, along_x: false, amp: 10.5, speed: 2.5 },
        Lane { x: -15.0, z: 0.0, along_x: false, amp: 10.5, speed: 2.5 },
        Lane { x: 0.0, z: 15.5, along_x: true, amp: 10.5, speed: 2.5 },
        Lane { x: 0.0, z: -15.5, along_x: true, amp: 10.5, speed: 2.5 },
        Lane { x: 0.0, z: -32.0, along_x: true, amp: 10.0, speed: 2.2 },
        Lane { x: 0.0, z: 32.0, along_x: true, amp: 10.0, speed: 2.2 },
        Lane { x: 31.3, z: -2.0, along_x: false, amp: 4.0, speed: 2.8 },
        Lane { x: -31.3, z: -2.0, along_x: false, amp: 4.0, speed: 2.8 },
    ];
    m.micro_defs = vec![
        (0.0, 16.0), (-16.0, 0.0), (16.0, 0.0), (0.0, -16.0), (-8.0, 18.5), (8.0, 18.5),
        (-8.0, -18.5), (8.0, -18.5), (-15.0, -8.0), (15.0, 8.0), (-15.0, 8.0), (15.0, -8.0),
        (0.0, -32.0), (0.0, 32.0), (-22.0, 8.0), (22.0, 8.0),
    ];
    m
}

fn build_sky_garden() -> MapBuilder {
    let mut m = MapBuilder::new();

    // Corner terraces 0.30 with pavilions and planter/bench crates.
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let (x0, x1) = if sx > 0.0 { (18.0, 35.5) } else { (-35.5, -18.0) };
            let (z0, z1) = if sz > 0.0 { (18.0, 35.5) } else { (-35.5, -18.0) };
            m.plat(x0, x1, z0, z1, 0.30);
            let (px0, px1) = if sx > 0.0 { (30.0, 35.0) } else { (-35.0, -30.0) };
            let (pz0, pz1) = if sz > 0.0 { (30.0, 35.0) } else { (-35.0, -30.0) };
            m.building(px0, px1, pz0, pz1, 4.5);
            m.c(sx * 24.0, sz * 30.5, 0.9, 1.55);
            m.c(sx * 30.5, sz * 24.0, 0.9, 1.55);
        }
    }

    // Central stage 0.30 + columns + monument.
    m.plat(-6.0, 6.0, -6.0, 6.0, 0.30);
    m.r(-1.1, 1.1, -1.1, 1.1, 4.2, 4);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.r(sx * 4.7 - 0.45, sx * 4.7 + 0.45, sz * 4.7 - 0.45, sz * 4.7 + 0.45, 4.4, 4);
        }
    }

    // Hedge beds on axes.
    m.r(-26.0, -17.0, -1.2, 1.2, 1.25, 3);
    m.r(17.0, 26.0, -1.2, 1.2, 1.25, 3);
    m.r(-1.2, 1.2, -26.0, -17.0, 1.25, 3);
    m.r(-1.2, 1.2, 17.0, 26.0, 1.25, 3);

    // Diagonal cover planters.
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.c(sx * 14.0, sz * 15.8, 0.95, 1.3);
            m.c(sx * 20.0, sz * 6.0, 0.8, 1.35);
            m.c(sx * 6.0, sz * 20.0, 0.8, 1.35);
        }
    }

    m.spawns = vec![
        (-13.0, 31.5), (-7.0, 32.6), (-2.5, 29.2), (2.5, 29.4), (7.0, 32.4), (13.0, 31.0),
        (0.0, 33.2), (10.0, 27.2),
        (-13.0, -31.5), (-7.0, -32.6), (-2.5, -29.2), (2.5, -29.4), (7.0, -32.4),
        (13.0, -31.0), (0.0, -33.2), (-10.0, -27.2),
    ];
    m.static_defs = vec![
        (13.0, 0.0), (-13.0, 0.0), (0.0, 13.0), (0.0, -13.0), (30.0, 0.0), (-30.0, 0.0),
        (11.0, 10.0), (-11.0, -10.0), (-11.0, 10.0), (11.0, -10.0), (0.0, 29.0), (0.0, -29.0),
        (15.0, 8.0), (-15.0, -8.0), (8.0, 26.0), (-8.0, -26.0),
    ];
    m.lanes = vec![
        Lane { x: -13.0, z: 0.0, along_x: false, amp: 10.0, speed: 2.5 },
        Lane { x: 13.0, z: 0.0, along_x: false, amp: 10.0, speed: 2.5 },
        Lane { x: 0.0, z: 13.0, along_x: true, amp: 10.0, speed: 2.5 },
        Lane { x: 0.0, z: -13.0, along_x: true, amp: 10.0, speed: 2.5 },
        Lane { x: 0.0, z: 30.0, along_x: true, amp: 12.0, speed: 2.2 },
        Lane { x: 0.0, z: -30.0, along_x: true, amp: 12.0, speed: 2.2 },
        Lane { x: 30.0, z: 0.0, along_x: false, amp: 10.0, speed: 2.5 },
        Lane { x: -30.0, z: 0.0, along_x: false, amp: 10.0, speed: 2.5 },
    ];
    m.micro_defs = vec![
        (13.0, 0.0), (-13.0, 0.0), (0.0, 13.0), (0.0, -13.0), (9.0, 9.0), (-9.0, -9.0),
        (-9.0, 9.0), (9.0, -9.0), (30.0, 8.0), (-30.0, 8.0), (8.0, 30.0), (-8.0, 30.0),
        (8.0, -30.0), (-8.0, -30.0), (24.0, 8.0), (-24.0, -8.0),
    ];
    m
}

/// The original pre-map ORB ARENA layout, restored verbatim as map #5.
/// Geometry, spawn grid, targets, lanes and micro positions match the old generator.
fn build_old_arena() -> MapDef {
    let mut solids: Vec<Obstacle> = Vec::new();
    // Central core block.
    solids.push(Obstacle::new(0.0, 0.0, 4.0, 4.0, 2.4, 5));

    // Four pillars near the center.
    for &sx in &[-1.0f32, 1.0] {
        for &sz in &[-1.0f32, 1.0] {
            solids.push(Obstacle::new(sx * 8.0, sz * 8.0, 1.1, 1.1, 4.2, 4));
        }
    }

    // Mid walls (rotationally symmetric).
    solids.push(Obstacle::new(-16.0, -9.0, 5.0, 0.6, 3.2, 0));
    solids.push(Obstacle::new(16.0, 9.0, 5.0, 0.6, 3.2, 0));
    solids.push(Obstacle::new(-16.0, 9.0, 0.6, 4.0, 3.2, 0));
    solids.push(Obstacle::new(16.0, -9.0, 0.6, 4.0, 3.2, 0));

    // Containers in the four outer corners.
    solids.push(Obstacle::new(-24.0, -22.0, 3.5, 1.4, 2.6, 1));
    solids.push(Obstacle::new(24.0, 22.0, 3.5, 1.4, 2.6, 1));
    solids.push(Obstacle::new(-24.0, 22.0, 1.4, 3.5, 2.6, 1));
    solids.push(Obstacle::new(24.0, -22.0, 1.4, 3.5, 2.6, 1));

    // Corner towers.
    for &sx in &[-1.0f32, 1.0] {
        for &sz in &[-1.0f32, 1.0] {
            solids.push(Obstacle::new(sx * 29.0, sz * 29.0, 3.0, 3.0, 5.0, 4));
        }
    }

    // Edge towers.
    solids.push(Obstacle::new(0.0, 28.0, 2.2, 2.2, 4.8, 4));
    solids.push(Obstacle::new(0.0, -28.0, 2.2, 2.2, 4.8, 4));
    solids.push(Obstacle::new(28.0, 0.0, 2.2, 2.2, 4.8, 4));
    solids.push(Obstacle::new(-28.0, 0.0, 2.2, 2.2, 4.8, 4));

    // Low barriers around center.
    for &sx in &[-1.0f32, 1.0] {
        for &sz in &[-1.0f32, 1.0] {
            solids.push(Obstacle::new(sx * 5.0, sz * 16.0, 2.4, 0.45, 1.2, 3));
            solids.push(Obstacle::new(sx * 16.0, sz * 5.0, 0.45, 2.4, 1.2, 3));
        }
    }

    // Crate clusters.
    let crates: [(f32, f32, f32); 8] = [
        (-12.0, 21.0, 1.5),
        (-13.8, 21.7, 1.15),
        (12.0, -21.0, 1.5),
        (13.8, -21.7, 1.15),
        (21.0, 12.0, 1.5),
        (21.7, 13.8, 1.15),
        (-21.0, -12.0, 1.5),
        (-21.7, -13.8, 1.15),
    ];
    for (x, z, h) in crates {
        solids.push(Obstacle::new(x, z, 0.85, 0.85, h, 2));
    }
    // A few extra crates further out.
    let crates2: [(f32, f32, f32); 6] = [
        (-6.0, -24.0, 1.4),
        (6.0, 24.0, 1.4),
        (24.0, -6.0, 1.4),
        (-24.0, 6.0, 1.4),
        (-30.0, -10.0, 1.7),
        (30.0, 10.0, 1.7),
    ];
    for (x, z, h) in crates2 {
        solids.push(Obstacle::new(x, z, 0.9, 0.9, h, 2));
    }

    let mut def = MapDef {
        id: MapId::OldArena,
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

    // Player spawns must be clear; fall back to (-8, 32) if something overlaps.
    let fallback = Vector3::new(-8.0, 0.0, 32.0);
    for i in 0..def.player_spawns.len() {
        let sp = def.player_spawns[i];
        if !def.point_clear(sp.x, sp.z, 0.8) {
            def.player_spawns[i] = fallback;
        }
    }

    // Spawn candidates grid (step 2 m).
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

    // Static target positions (curated, then filtered for clearance & spacing).
    let curated: [(f32, f32); 22] = [
        (0.0, 12.0),
        (0.0, -13.0),
        (-12.0, 8.0),
        (12.0, -8.0),
        (-12.0, -8.0),
        (12.0, 8.0),
        (-20.0, 0.0),
        (20.0, 0.0),
        (-6.0, 24.0),
        (6.0, -24.0),
        (6.0, 24.0),
        (-6.0, -24.0),
        (0.0, 20.0),
        (0.0, -20.0),
        (-28.0, 12.0),
        (28.0, -12.0),
        (-28.0, -12.0),
        (28.0, 12.0),
        (-14.0, 24.0),
        (14.0, -24.0),
        (14.0, 24.0),
        (-14.0, -24.0),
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
    // Fill up to 12 from spawn candidates if needed.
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

    // Strafe lanes (curated, validated).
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
        if ok {
            def.lanes.push(Lane { x, z, along_x, amp, speed });
        }
    }

    // Micro centers.
    let micro_defs: [(f32, f32); 16] = [
        (5.5, 5.5),
        (-5.5, 5.5),
        (5.5, -5.5),
        (-5.5, -5.5),
        (10.5, 0.0),
        (-10.5, 0.0),
        (0.0, 10.5),
        (0.0, -10.5),
        (11.5, 11.5),
        (-11.5, 11.5),
        (11.5, -11.5),
        (-11.5, -11.5),
        (5.6, 10.6),
        (-5.6, -10.6),
        (-10.6, 5.6),
        (10.6, -5.6),
    ];
    for (x, z) in micro_defs {
        if def.point_clear(x, z, 1.45) {
            def.micro_centers.push(Vector3::new(x, 0.0, z));
        }
    }
    // Fallback so there are always at least a few micro positions.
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

impl MapDef {
    pub fn from_id(id: MapId) -> Self {
        match id {
            MapId::OldArena => build_old_arena(),
            MapId::Sandstone => build_sandstone().finish(id),
            MapId::FrostPort => build_frost_port().finish(id),
            MapId::Foundry => build_foundry().finish(id),
            MapId::SkyGarden => build_sky_garden().finish(id),
            MapId::Dust2 => build_dust2().finish(id),
        }
    }

    /// Default arena map (SANDSTONE).
    pub fn new() -> Self {
        Self::from_id(MapId::Sandstone)
    }
}

impl MapBuilder {
    fn finish(self, id: MapId) -> MapDef {
        let mut def = MapDef {
            id,
            solids: self.solids,
            spawn_candidates: Vec::new(),
            player_spawns: Vec::new(),
            static_spawns: Vec::new(),
            lanes: Vec::new(),
            micro_centers: Vec::new(),
        };

        // Player spawns: keep valid entries, preserve the 0.75 m clearance rule.
        for (x, z) in self.spawns {
            if def.point_clear(x, z, 0.75) {
                def.player_spawns.push(Vector3::new(x, 0.0, z));
            }
        }
        if def.player_spawns.is_empty() {
            def.player_spawns.push(Vector3::new(0.0, 0.0, 0.0));
        }

        // Spawn candidates grid (2 m step) clear of geometry and initial spawns.
        let mut z = -ARENA_HALF + 2.0;
        while z <= ARENA_HALF - 2.0 + 0.001 {
            let mut x = -ARENA_HALF + 2.0;
            while x <= ARENA_HALF - 2.0 + 0.001 {
                if def.clearance(x, z) >= 1.7
                    && def.player_spawns.iter().all(|p| (p.x - x).hypot(p.z - z) >= 4.5)
                {
                    def.spawn_candidates.push(Vector3::new(x, 0.0, z));
                }
                x += 2.0;
            }
            z += 2.0;
        }

        // Validation grid used for static/micro fill (matches map tooling).
        let mut grid: Vec<(f32, f32)> = Vec::new();
        let mut gz = -ARENA_HALF + 2.0;
        while gz <= ARENA_HALF - 2.0 + 0.001 {
            let mut gx = -ARENA_HALF + 2.0;
            while gx <= ARENA_HALF - 2.0 + 0.001 {
                if def.point_clear(gx, gz, 1.5) {
                    grid.push((gx, gz));
                }
                gx += 2.0;
            }
            gz += 2.0;
        }

        // Static targets: curated, filtered by clearance and spacing, then filled to 16.
        for (x, z) in self.static_defs {
            if !def.point_clear(x, z, 1.5) {
                continue;
            }
            if def.static_spawns.iter().all(|p| (p.x - x).hypot(p.z - z) >= 3.8) {
                def.static_spawns.push(Vector3::new(x, 0.0, z));
            }
        }
        let curated_static = def.static_spawns.clone();
        for &(x, z) in &grid {
            if def.static_spawns.len() >= 16 {
                break;
            }
            if def.static_spawns.iter().all(|p| (p.x - x).hypot(p.z - z) >= 3.4) {
                def.static_spawns.push(Vector3::new(x, 0.0, z));
            }
        }
        if def.static_spawns.is_empty() {
            if let Some(&(x, z)) = grid.first() {
                def.static_spawns.push(Vector3::new(x, 0.0, z));
            } else if let Some(p) = curated_static.first() {
                def.static_spawns.push(*p);
            } else {
                def.static_spawns.push(Vector3::new(0.0, 0.0, 20.0));
            }
        }

        // Strafe lanes: every sample along the sweep must be clear.
        for lane in self.lanes {
            let mut ok = true;
            for i in 0..=20 {
                let t = -lane.amp + 2.0 * lane.amp * (i as f32 / 20.0);
                let (px, pz) = if lane.along_x {
                    (lane.x + t, lane.z)
                } else {
                    (lane.x, lane.z + t)
                };
                if !def.point_clear(px, pz, 1.0) {
                    ok = false;
                    break;
                }
            }
            if ok {
                def.lanes.push(lane);
            }
        }
        if def.lanes.is_empty() {
            def.lanes.push(Lane { x: 0.0, z: 20.0, along_x: true, amp: 0.0, speed: 0.0 });
        }

        // Micro targets: curated points filtered by 1.45 m clearance.
        for (x, z) in self.micro_defs {
            if def.point_clear(x, z, 1.45) {
                def.micro_centers.push(Vector3::new(x, 0.0, z));
            }
        }
        if def.micro_centers.len() < 10 {
            for &(x, z) in &grid {
                if def.micro_centers.len() >= 14 {
                    break;
                }
                if def.point_clear(x, z, 1.45)
                    && def.micro_centers.iter().all(|p| (p.x - x).hypot(p.z - z) >= 1.6)
                {
                    def.micro_centers.push(Vector3::new(x, 0.0, z));
                }
            }
        }
        if def.micro_centers.is_empty() {
            def.micro_centers.push(Vector3::new(5.5, 0.0, 5.5));
            def.micro_centers.push(Vector3::new(-5.5, 0.0, 5.5));
            def.micro_centers.push(Vector3::new(5.5, 0.0, -5.5));
            def.micro_centers.push(Vector3::new(-5.5, 0.0, -5.5));
        }

        if def.spawn_candidates.is_empty() {
            def.spawn_candidates.push(Vector3::new(0.0, 0.0, 0.0));
        }

        def
    }
}

// ================================================================== collision queries

impl MapDef {
    /// Distance from point (x,z) to the closest obstacle surface (0 if inside).
    /// Used for all ground-level layout validation (spawns, lanes, targets).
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

    /// Circle vs box overlap test (2D).
    fn circle_overlaps_box(x: f32, z: f32, radius: f32, o: &Obstacle) -> bool {
        let cx = x.clamp(o.min_x(), o.max_x());
        let cz = z.clamp(o.min_z(), o.max_z());
        let dx = x - cx;
        let dz = z - cz;
        dx * dx + dz * dz <= radius * radius + 1e-6
    }

    /// Highest walkable surface under a circle whose top is no higher than `max_top`.
    /// The floor is always y = 0.
    pub fn support_height(&self, x: f32, z: f32, radius: f32, max_top: f32) -> f32 {
        let mut best = 0.0f32;
        for o in &self.solids {
            if o.h <= max_top + 1e-4 && o.h > best && Self::circle_overlaps_box(x, z, radius, o) {
                best = o.h;
            }
        }
        best
    }

    /// Ground-level resolver used by bots / non-jumping entities: every solid blocks.
    pub fn resolve_circle(&self, pos: Vector3, radius: f32) -> Vector3 {
        let mut x = pos.x;
        let mut z = pos.z;
        let limit = ARENA_HALF - radius - 0.02;
        for _pass in 0..3 {
            let before = (x,z);
            x = x.clamp(-limit, limit);
            z = z.clamp(-limit, limit);
            for o in &self.solids {
                let minx = o.min_x();
                let maxx = o.max_x();
                let minz = o.min_z();
                let maxz = o.max_z();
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
            if before == (x,z) { break; }
        }
        x = x.clamp(-limit, limit);
        z = z.clamp(-limit, limit);
        Vector3::new(x, pos.y, z)
    }

    /// Resolver for a player standing at `feet_y`. Obstacles whose tops are within
    /// step height are walkable and do not push the player horizontally.
    pub fn resolve_circle_at(&self, pos: Vector3, radius: f32, feet_y: f32) -> Vector3 {
        let mut x = pos.x;
        let mut z = pos.z;
        let limit = ARENA_HALF - radius - 0.02;
        let reach = feet_y + STEP_UP;
        for _pass in 0..3 {
            let before = (x,z);
            x = x.clamp(-limit, limit);
            z = z.clamp(-limit, limit);
            for o in &self.solids {
                if o.h <= reach + 1e-4 {
                    continue;
                }
                let minx = o.min_x();
                let maxx = o.max_x();
                let minz = o.min_z();
                let maxz = o.max_z();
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
            if before == (x,z) { break; }
        }
        x = x.clamp(-limit, limit);
        z = z.clamp(-limit, limit);
        Vector3::new(x, pos.y, z)
    }

    /// Ground-level circle move with substeps (legacy bots / no vertical physics).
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

    /// Moves a player with gravity, ledge step-up/step-down, jumping and landing.
    /// `wish` is a horizontal direction (length <= 1); `speed` is m/s.
    pub fn step_move(
        &self,
        pos: Vector3,
        vel_y: f32,
        mut grounded: bool,
        wish: Vector3,
        speed: f32,
        jump: bool,
        dt: f32,
        radius: f32,
    ) -> MoveResult {
        let mut p = Vector3::new(pos.x, pos.y.max(0.0), pos.z);
        let mut vy = vel_y;

        if grounded && jump {
            vy = JUMP_SPEED;
            grounded = false;
        }

        // Horizontal motion with substeps. Blockers are evaluated at the current
        // feet height so airborne players can clear/vault obstacles near the apex.
        let wx = wish.x;
        let wz = wish.z;
        let wl = (wx * wx + wz * wz).sqrt();
        let dx = if wl > 1e-5 { wx / wl * speed * dt } else { 0.0 };
        let dz = if wl > 1e-5 { wz / wl * speed * dt } else { 0.0 };
        let dist = (dx * dx + dz * dz).sqrt();
        if dist > 1e-6 {
            let steps = ((dist / 0.18).ceil() as i32).clamp(1, 32);
            let sx = dx / steps as f32;
            let sz = dz / steps as f32;
            for _ in 0..steps {
                let nxt = Vector3::new(p.x + sx, p.y, p.z + sz);
                p = self.resolve_circle_at(nxt, radius, p.y);
            }
        }
        let moved = ((p.x - pos.x).powi(2) + (p.z - pos.z).powi(2)).sqrt();

        if grounded {
            let support = self.support_height(p.x, p.z, radius, p.y + STEP_UP);
            if support >= p.y - STEP_UP - 1e-3 {
                // Walk up small steps and down small ledges smoothly.
                p.y = support.max(0.0);
                vy = 0.0;
                grounded = true;
            } else {
                // Walked off a tall ledge: start falling.
                grounded = false;
                vy = 0.0;
            }
        } else {
            let old_y = p.y;
            let old_vy = vy;
            vy = (vy - GRAVITY * dt).clamp(-MAX_FALL_SPEED, JUMP_SPEED);
            let mut new_y = old_y + (old_vy + vy) * 0.5 * dt;
            if vy <= 0.0 {
                // Land on the highest surface at or slightly above the feet.
                let support = self.support_height(p.x, p.z, radius, old_y + STEP_UP);
                if new_y <= support + 1e-4 {
                    new_y = support;
                    vy = 0.0;
                    grounded = true;
                }
            }
            if new_y <= 0.0 {
                new_y = 0.0;
                vy = 0.0;
                grounded = true;
            }
            p.y = new_y;
        }

        MoveResult { pos: p, vel_y: vy, grounded, moved }
    }

    /// Nearest wall hit distance along a unit ray, up to max_t. Ignores obstacles behind origin.
    pub fn raycast(&self, origin: Vector3, dir: Vector3, max_t: f32) -> f32 {
        let mut best = max_t;
        if dir.y < -1e-8 {
            best = best.min(-origin.y / dir.y);
        }
        for (start, delta) in [(origin.x,dir.x),(origin.z,dir.z)] {
            if delta.abs() < 1e-8 { continue; }
            let distance = (ARENA_HALF.copysign(delta)-start)/delta;
            if distance > 0.0 && origin.y + dir.y * distance <= 6.0 {
                best = best.min(distance);
            }
        }
        for o in &self.solids {
            let bmin = [o.min_x(), 0.0, o.min_z()];
            let bmax = [o.max_x(), o.h, o.max_z()];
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
                best = tmin;
            }
        }
        best
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MoveResult {
    pub pos: Vector3,
    pub vel_y: f32,
    pub grounded: bool,
    pub moved: f32,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn open_map() -> MapDef {
        MapDef {
            id: MapId::OldArena,
            solids: Vec::new(),
            spawn_candidates: Vec::new(),
            player_spawns: vec![Vector3::new(0.0, 0.0, 0.0)],
            static_spawns: Vec::new(),
            lanes: Vec::new(),
            micro_centers: Vec::new(),
        }
    }

    fn simulate(
        map: &MapDef,
        start: Vector3,
        wish: Vector3,
        jump_first: bool,
        frames: usize,
        dt: f32,
    ) -> (Vector3, f32, bool, f32, bool) {
        let mut p = start;
        let mut vy = 0.0;
        let mut grounded = true;
        let mut max_y = start.y;
        let mut was_airborne = false;
        for i in 0..frames {
            let res = map.step_move(
                p,
                vy,
                grounded,
                wish,
                MOVE_SPEED,
                jump_first && i == 0,
                dt,
                PLAYER_RADIUS,
            );
            p = res.pos;
            vy = res.vel_y;
            grounded = res.grounded;
            max_y = max_y.max(p.y);
            if !grounded {
                was_airborne = true;
            }
        }
        (p, vy, grounded, max_y, was_airborne)
    }

    #[test]
    fn map_registry_round_trips_all_six() {
        assert_eq!(MapId::ALL.len(), 6);
        for (i, id) in MapId::ALL.iter().enumerate() {
            assert_eq!(id.id() as usize, i);
            assert_eq!(MapId::from_id(id.id()), *id);
            assert_eq!(MapId::from_key(id.key()), *id);
            assert_eq!(MapDef::from_id(*id).id, *id);
            assert!(!id.name().is_empty());
            assert!(!id.desc().is_empty());
        }
        for key in ["old", "classic", "orb_arena", "arena", "4"] {
            assert_eq!(MapId::from_key(key), MapId::OldArena);
        }
        for key in ["dust2", "dust_2", "d2", "5", " DUST2 "] {
            assert_eq!(MapId::from_key(key), MapId::Dust2);
        }
        assert_eq!(MapId::from_id(5), MapId::Dust2);
        assert_eq!(MapId::from_id(255), MapId::Sandstone);
    }

    #[test]
    fn all_six_maps_are_playable_and_well_formed() {
        for id in MapId::ALL {
            let map = MapDef::from_id(id);
            assert_eq!(map.id, id);
            assert!(!map.solids.is_empty(), "{id:?}");
            assert!(map.player_spawns.len() >= 8, "{id:?} player spawns {}", map.player_spawns.len());
            assert!(map.static_spawns.len() >= 8, "{id:?} static spawns {}", map.static_spawns.len());
            assert!(!map.lanes.is_empty(), "{id:?} has no lanes");
            assert!(!map.micro_centers.is_empty(), "{id:?} has no micro centers");
            assert!(!map.spawn_candidates.is_empty(), "{id:?} has no spawn candidates");

            for o in &map.solids {
                assert!(o.hx > 0.0 && o.hz > 0.0 && o.h > 0.0, "{id:?} degenerate solid");
                assert!(o.min_x() >= -ARENA_HALF && o.max_x() <= ARENA_HALF, "{id:?} solid out of bounds");
                assert!(o.min_z() >= -ARENA_HALF && o.max_z() <= ARENA_HALF, "{id:?} solid out of bounds");
            }
            for p in &map.player_spawns {
                assert_eq!(p.y, 0.0);
                assert!(map.point_clear(p.x, p.z, 0.75), "{id:?} blocked player spawn {p:?}");
            }
            for p in &map.static_spawns {
                assert_eq!(p.y, 0.0);
                assert!(map.point_clear(p.x, p.z, 1.0), "{id:?} blocked static spawn {p:?}");
            }
            for c in &map.spawn_candidates {
                assert_eq!(c.y, 0.0);
                assert!(map.point_clear(c.x, c.z, 1.5), "{id:?} blocked spawn candidate {c:?}");
            }
            for lane in &map.lanes {
                for i in 0..=10 {
                    let t = -lane.amp + 2.0 * lane.amp * (i as f32 / 10.0);
                    let (x, z) = if lane.along_x {
                        (lane.x + t, lane.z)
                    } else {
                        (lane.x, lane.z + t)
                    };
                    assert!(map.point_clear(x, z, 1.0), "{id:?} blocked lane point ({x},{z})");
                }
            }
            for m in &map.micro_centers {
                assert_eq!(m.y, 0.0);
                assert!(map.point_clear(m.x, m.z, 1.0), "{id:?} blocked micro center {m:?}");
            }
        }
    }

    #[test]
    fn map_geometry_counts_and_old_arena_landmarks() {
        let expected = [
            (MapId::Sandstone, 16usize, 16usize, 13usize, 13usize),
            (MapId::FrostPort, 17, 16, 8, 16),
            (MapId::Foundry, 18, 16, 8, 16),
            (MapId::SkyGarden, 16, 16, 8, 16),
            (MapId::Dust2, 16, 29, 10, 18),
        ];
        for (id, spawns, statics, lanes, micro) in expected {
            let m = MapDef::from_id(id);
            println!(
                "{id:?} counts: solids={} spawns={} static={} lanes={} micro={} candidates={}",
                m.solids.len(),
                m.player_spawns.len(),
                m.static_spawns.len(),
                m.lanes.len(),
                m.micro_centers.len(),
                m.spawn_candidates.len(),
            );
            assert_eq!(m.player_spawns.len(), spawns, "{id:?} spawns");
            assert_eq!(m.static_spawns.len(), statics, "{id:?} static");
            assert_eq!(m.lanes.len(), lanes, "{id:?} lanes");
            assert_eq!(m.micro_centers.len(), micro, "{id:?} micro");
        }

        // Landmark checks for the rebuilt Sandstone: raised mid bridge and both site plateaus.
        let sand = MapDef::from_id(MapId::Sandstone);
        for &(cx, cz, hx, hz, h) in &[
            (0.0f32, 0.0f32, 2.0f32, 2.0f32, 0.60f32),
            (27.5, -28.75, 5.5, 4.25, 0.50),
            (-27.5, -28.75, 5.5, 4.25, 0.50),
        ] {
            assert!(
                sand.solids.iter().any(|o| o.style == 6
                    && (o.cx - cx).abs() < 1e-4
                    && (o.cz - cz).abs() < 1e-4
                    && (o.hx - hx).abs() < 1e-4
                    && (o.hz - hz).abs() < 1e-4
                    && (o.h - h).abs() < 1e-4),
                "Sandstone missing platform ({cx},{cz})"
            );
        }
        // Dust2 landmarks: xbox crate in mid, mid doors, A/B plateaus.
        let d2 = MapDef::from_id(MapId::Dust2);
        assert!(d2
            .solids
            .iter()
            .any(|o| o.style == 2 && (o.cx + 2.6).abs() < 1e-4 && (o.cz - 9.0).abs() < 1e-4));
        assert!(d2
            .solids
            .iter()
            .any(|o| o.style == 6 && (o.cx - 31.55).abs() < 1e-4 && (o.cz + 19.0).abs() < 1e-4));
        assert!(d2
            .solids
            .iter()
            .any(|o| o.style == 6 && (o.cx + 31.55).abs() < 1e-4 && (o.cz + 19.0).abs() < 1e-4));

        let old = MapDef::from_id(MapId::OldArena);
        println!(
            "OldArena counts: solids={} spawns={} static={} lanes={} micro={} candidates={}",
            old.solids.len(),
            old.player_spawns.len(),
            old.static_spawns.len(),
            old.lanes.len(),
            old.micro_centers.len(),
            old.spawn_candidates.len(),
        );
        assert_eq!(old.solids.len(), 43);
        assert!(old.solids.iter().any(|o| {
            o.style == 5 && (o.cx, o.cz, o.hx, o.hz, o.h) == (0.0, 0.0, 4.0, 4.0, 2.4)
        }));
        for &(sx, sz) in &[(-1.0f32, -1.0f32), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)] {
            assert!(old.solids.iter().any(|o| {
                o.style == 4 && (o.cx, o.cz, o.hx, o.hz, o.h) == (sx * 8.0, sz * 8.0, 1.1, 1.1, 4.2)
            }));
            assert!(old.solids.iter().any(|o| {
                o.style == 4 && (o.cx, o.cz, o.hx, o.hz, o.h) == (sx * 29.0, sz * 29.0, 3.0, 3.0, 5.0)
            }));
        }
        for &(x, z) in &[(0.0f32, 28.0f32), (0.0, -28.0), (28.0, 0.0), (-28.0, 0.0)] {
            assert!(old.solids.iter().any(|o| {
                o.style == 4 && (o.cx, o.cz, o.hx, o.hz, o.h) == (x, z, 2.2, 2.2, 4.8)
            }));
        }
        assert_eq!(old.player_spawns.len(), 8);
        assert_eq!(old.player_spawns[0], Vector3::new(-8.0, 0.0, 32.0));
        assert_eq!(old.player_spawns[7], Vector3::new(11.5, 0.0, 34.2));
        assert_eq!(old.static_spawns.len(), 14);
        assert_eq!(old.lanes.len(), 10);
        assert_eq!(old.micro_centers.len(), 16);
        assert_eq!(old.spawn_candidates.len(), 602);
    }

    #[test]
    fn consistent_jump_across_frame_rates_and_impacts_on_arena_shell() {
        let map = open_map();
        for fps in [30,60,144,240] {
            let (_,_,landed,peak,_) = simulate(&map,Vector3::ZERO,Vector3::ZERO,true,fps,1.0/fps as f32);
            assert!(landed && (peak - 1.225).abs() < 0.004, "{fps} fps: apex {peak}");
        }
        let eye = Vector3::new(0.0,1.65,0.0);
        assert_eq!(map.raycast(eye,Vector3::DOWN,160.0),1.65);
        assert_eq!(map.raycast(eye,Vector3::LEFT,160.0),ARENA_HALF);
        assert_eq!(map.raycast(eye,Vector3::UP,160.0),160.0);
    }

    #[test]
    fn jump_arc_rises_and_lands_on_floor() {
        let map = open_map();
        let dt = 1.0 / 120.0;
        let (pos, vy, grounded, max_y, airborne) =
            simulate(&map, Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.0, 0.0, 0.0), true, 360, dt);
        assert!(airborne, "jump never left the ground");
        assert!(max_y > 1.0 && max_y < 1.35, "unexpected jump apex {max_y}");
        assert!(grounded, "player never landed");
        assert!(pos.y.abs() < 1e-3, "landed at {}", pos.y);
        assert!(vy.abs() < 1e-3);
    }

    #[test]
    fn walk_up_low_platform_and_back_down() {
        let mut map = open_map();
        map.solids.push(Obstacle::new(0.0, 0.0, 1.5, 1.5, 0.55, 6));
        let dt = 1.0 / 120.0;
        let start = Vector3::new(-2.6, 0.0, 0.0);
        let wish = Vector3::new(1.0, 0.0, 0.0);
        let mut p = start;
        let mut vy = 0.0f32;
        let mut grounded = true;
        let mut reached_top = false;
        let mut back_on_floor = false;
        for _ in 0..180 {
            let res = map.step_move(p, vy, grounded, wish, MOVE_SPEED, false, dt, PLAYER_RADIUS);
            p = res.pos;
            vy = res.vel_y;
            grounded = res.grounded;
            if grounded && (p.y - 0.55).abs() < 1e-3 {
                reached_top = true;
            }
            if reached_top && grounded && p.y.abs() < 1e-3 && p.x > 2.2 {
                back_on_floor = true;
            }
        }
        assert!(reached_top, "player did not step onto 0.55 m platform");
        assert!(back_on_floor, "player did not step down to the floor");
    }

    #[test]
    fn jump_mantles_crate_then_falls_off() {
        let mut map = open_map();
        map.solids.push(Obstacle::new(0.0, 0.0, 1.0, 2.0, 1.4, 2));
        let dt = 1.0 / 120.0;
        let start = Vector3::new(-2.6, 0.0, 0.0);
        let wish = Vector3::new(1.0, 0.0, 0.0);

        // 0.5 s: should have jumped and mantled onto the 1.4 m crate.
        let (pos, _vy, grounded, _max_y, _air) = simulate(&map, start, wish, true, 60, dt);
        assert!(grounded);
        assert!((pos.y - 1.4).abs() < 1e-3, "expected crate top 1.4, got {}", pos.y);

        // 1.2 s: should have walked off the far side and landed on the floor.
        let (pos, _vy, grounded, _max_y, _air) = simulate(&map, start, wish, true, 144, dt);
        assert!(grounded, "did not land after walking off crate");
        assert!(pos.y.abs() < 1e-3, "expected floor, got y={}", pos.y);
        assert!(pos.x > 2.0, "did not cross the crate, x={}", pos.x);
    }

    #[test]
    fn tall_wall_blocks_both_walking_and_jumping() {
        let mut map = open_map();
        map.solids.push(Obstacle::new(0.0, 0.0, 0.5, 3.0, 2.4, 0));
        let dt = 1.0 / 120.0;
        let start = Vector3::new(-2.6, 0.0, 0.0);
        let wish = Vector3::new(1.0, 0.0, 0.0);

        let (pos, _vy, _grounded, _max_y, _air) = simulate(&map, start, wish, false, 180, dt);
        assert!(pos.x <= -0.5 - PLAYER_RADIUS + 0.01, "walked through wall: x={}", pos.x);

        let (pos, _vy, grounded, max_y, _air) = simulate(&map, start, wish, true, 180, dt);
        assert!(pos.x <= -0.5 - PLAYER_RADIUS + 0.01, "jumped through wall: x={}", pos.x);
        assert!(grounded && max_y < 1.4 && pos.y.abs() < 1e-3);
    }
}
