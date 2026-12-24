use crate::map::{MapDef, MapId, Obstacle};
use crate::sim::PlayerState;
use godot::classes::base_material_3d::{ShadingMode, TextureFilter, TextureParam};
use godot::classes::environment::{AmbientSource, BgMode, FogMode, ToneMapper};
use godot::classes::image::Format;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::{
    Camera3D, CapsuleMesh, Control, DirectionalLight3D, Environment, Image, ImageTexture, Mesh, MeshInstance3D, Node3D,
    ProceduralSkyMaterial, Sky, SphereMesh, StandardMaterial3D, TorusMesh, WorldEnvironment,
};
use godot::prelude::*;
use std::collections::{BTreeMap, HashMap};

use crate::sim::{BODY_HEIGHT, BODY_RADIUS, HEAD_CENTER_Y, HEAD_RADIUS};

fn col(r: f32, g: f32, b: f32) -> Color {
    Color::from_rgba(r, g, b, 1.0)
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::from_rgba(r, g, b, a)
}

/// Soft lit material: plain albedo under the arena's gentle lighting (no emission/glow).
pub fn std_mat(albedo: Color, roughness: f32, metallic: f32) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_albedo(albedo);
    m.set_roughness(roughness);
    m.set_metallic(metallic);
    m
}

/// Unshaded flat material for tiny FX shards and the center orb.
fn unshaded_mat(color: Color) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_shading_mode(ShadingMode::UNSHADED);
    m.set_albedo(color);
    m
}

fn unit_box(size: Vector3) -> Gd<Mesh> {
    let mut m = godot::classes::BoxMesh::new_gd();
    m.set_size(size);
    m.upcast()
}

fn sphere_mesh(radius: f32, radial: i32, rings: i32) -> Gd<Mesh> {
    let mut s = SphereMesh::new_gd();
    s.set_radius(radius);
    s.set_height(radius * 2.0);
    s.set_radial_segments(radial);
    s.set_rings(rings);
    s.upcast()
}

fn torus_mesh(inner: f32, outer: f32, rings: i32, segs: i32) -> Gd<Mesh> {
    let mut t = TorusMesh::new_gd();
    t.set_inner_radius(inner);
    t.set_outer_radius(outer);
    t.set_rings(rings);
    t.set_ring_segments(segs);
    t.upcast()
}

fn add_mesh(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<Mesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    scale: Vector3,
) -> Gd<MeshInstance3D> {
    let mut m = MeshInstance3D::new_alloc();
    m.set_mesh(Some(mesh));
    m.set_material_override(Some(mat));
    m.set_position(pos);
    m.set_scale(scale);
    parent.add_child(&m);
    m
}

fn add_mesh_rot(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<Mesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    scale: Vector3,
    rot: Vector3,
) -> Gd<MeshInstance3D> {
    let mut m = add_mesh(parent, mesh, mat, pos, scale);
    m.set_rotation(rot);
    m
}

fn grid_texture(base: Color, minor: Color, major: Color) -> Option<Gd<ImageTexture>> {
    let size = 256i32;
    let mut img = Image::create_empty(size, size, true, Format::RGBA8)?;
    for y in 0..size {
        for x in 0..size {
            let mut c = base;
            if x % 32 == 0 || y % 32 == 0 {
                c = minor;
            }
            if x % 128 == 0 || y % 128 == 0 {
                c = major;
            }
            // soften adjacent pixels for a subtle inlaid line look
            if x % 128 == 1 || y % 128 == 1 {
                c = c.lerp(minor, 0.4);
            }
            img.set_pixel(x, y, c);
        }
    }
    let _ = img.generate_mipmaps();
    ImageTexture::create_from_image(&img)
}

/// Per-map colour palette for static geometry, sky, fog and floor.
struct Theme {
    sky_top: Color,
    sky_horizon: Color,
    sky_ground_bottom: Color,
    sky_ground_horizon: Color,
    fog: Color,
    fog_density: f32,
    ambient: Color,
    ambient_energy: f32,
    sun: Color,
    sun_energy: f32,
    fill: Color,
    fill_energy: f32,
    outer: Color,
    wall: Color,
    container: Color,
    crate_col: Color,
    barrier: Color,
    pillar: Color,
    core: Color,
    platform: Color,
    building: Color,
    trim_a: Color,
    trim_b: Color,
    trim_c: Color,
    trim_white: Color,
    grid_base: Color,
    grid_minor: Color,
    grid_major: Color,
    orb_core: Color,
}

/// Blue-and-black palette family for every map: maps stay distinct through
/// geometry, contrast and blue hue (steel, glacier, cobalt, midnight, neon),
/// while never leaving the blue / near-black spectrum.
fn theme_for(id: MapId) -> Theme {
    match id {
        MapId::Sandstone => Theme {
            sky_top: col(0.010, 0.024, 0.070),
            sky_horizon: col(0.10, 0.24, 0.46),
            sky_ground_bottom: col(0.012, 0.020, 0.042),
            sky_ground_horizon: col(0.060, 0.14, 0.27),
            fog: col(0.080, 0.18, 0.34),
            fog_density: 0.0038,
            ambient: col(0.18, 0.26, 0.42),
            ambient_energy: 0.74,
            sun: col(0.72, 0.86, 1.0),
            sun_energy: 1.05,
            fill: col(0.20, 0.42, 0.86),
            fill_energy: 0.34,
            outer: col(0.010, 0.018, 0.038),
            wall: col(0.27, 0.33, 0.45),
            container: col(0.080, 0.24, 0.42),
            crate_col: col(0.20, 0.28, 0.42),
            barrier: col(0.16, 0.24, 0.37),
            pillar: col(0.22, 0.30, 0.44),
            core: col(0.20, 0.27, 0.40),
            platform: col(0.26, 0.35, 0.50),
            building: col(0.22, 0.29, 0.42),
            trim_a: col(0.26, 0.84, 1.0),
            trim_b: col(0.25, 0.56, 1.0),
            trim_c: col(0.55, 0.80, 1.0),
            trim_white: col(0.86, 0.94, 1.0),
            grid_base: col(0.045, 0.070, 0.12),
            grid_minor: col(0.075, 0.115, 0.19),
            grid_major: col(0.16, 0.34, 0.58),
            orb_core: col(0.62, 0.92, 1.0),
        },
        MapId::FrostPort => Theme {
            sky_top: col(0.008, 0.022, 0.060),
            sky_horizon: col(0.16, 0.34, 0.55),
            sky_ground_bottom: col(0.010, 0.025, 0.045),
            sky_ground_horizon: col(0.080, 0.18, 0.32),
            fog: col(0.14, 0.28, 0.46),
            fog_density: 0.0038,
            ambient: col(0.20, 0.32, 0.50),
            ambient_energy: 0.76,
            sun: col(0.82, 0.94, 1.0),
            sun_energy: 1.05,
            fill: col(0.34, 0.58, 0.95),
            fill_energy: 0.34,
            outer: col(0.010, 0.025, 0.048),
            wall: col(0.16, 0.26, 0.40),
            container: col(0.12, 0.32, 0.52),
            crate_col: col(0.22, 0.34, 0.50),
            barrier: col(0.18, 0.28, 0.44),
            pillar: col(0.14, 0.24, 0.38),
            core: col(0.14, 0.24, 0.38),
            platform: col(0.32, 0.47, 0.66),
            building: col(0.16, 0.28, 0.46),
            trim_a: col(0.50, 0.92, 1.0),
            trim_b: col(0.36, 0.62, 1.0),
            trim_c: col(0.76, 0.90, 1.0),
            trim_white: col(0.88, 0.96, 1.0),
            grid_base: col(0.040, 0.070, 0.12),
            grid_minor: col(0.070, 0.125, 0.21),
            grid_major: col(0.22, 0.52, 0.78),
            orb_core: col(0.70, 0.95, 1.0),
        },
        MapId::Foundry => Theme {
            sky_top: col(0.012, 0.018, 0.045),
            sky_horizon: col(0.10, 0.18, 0.34),
            sky_ground_bottom: col(0.012, 0.018, 0.032),
            sky_ground_horizon: col(0.065, 0.10, 0.18),
            fog: col(0.10, 0.16, 0.28),
            fog_density: 0.0044,
            ambient: col(0.20, 0.25, 0.36),
            ambient_energy: 0.70,
            sun: col(0.76, 0.84, 1.0),
            sun_energy: 1.00,
            fill: col(0.38, 0.48, 0.86),
            fill_energy: 0.30,
            outer: col(0.018, 0.022, 0.036),
            wall: col(0.18, 0.22, 0.31),
            container: col(0.12, 0.22, 0.42),
            crate_col: col(0.24, 0.29, 0.39),
            barrier: col(0.22, 0.27, 0.38),
            pillar: col(0.16, 0.20, 0.30),
            core: col(0.20, 0.25, 0.42),
            platform: col(0.28, 0.33, 0.45),
            building: col(0.18, 0.23, 0.35),
            trim_a: col(0.32, 0.72, 1.0),
            trim_b: col(0.25, 0.50, 0.98),
            trim_c: col(0.66, 0.84, 1.0),
            trim_white: col(0.86, 0.92, 1.0),
            grid_base: col(0.045, 0.060, 0.10),
            grid_minor: col(0.075, 0.105, 0.17),
            grid_major: col(0.22, 0.40, 0.68),
            orb_core: col(0.60, 0.86, 1.0),
        },
        MapId::SkyGarden => Theme {
            sky_top: col(0.008, 0.024, 0.060),
            sky_horizon: col(0.10, 0.32, 0.45),
            sky_ground_bottom: col(0.010, 0.028, 0.036),
            sky_ground_horizon: col(0.050, 0.16, 0.22),
            fog: col(0.080, 0.22, 0.30),
            fog_density: 0.0032,
            ambient: col(0.18, 0.30, 0.38),
            ambient_energy: 0.74,
            sun: col(0.86, 0.95, 1.0),
            sun_energy: 0.98,
            fill: col(0.30, 0.58, 0.88),
            fill_energy: 0.32,
            outer: col(0.010, 0.026, 0.034),
            wall: col(0.14, 0.25, 0.31),
            container: col(0.12, 0.30, 0.37),
            crate_col: col(0.22, 0.32, 0.42),
            barrier: col(0.15, 0.29, 0.34),
            pillar: col(0.18, 0.29, 0.36),
            core: col(0.14, 0.26, 0.33),
            platform: col(0.24, 0.38, 0.44),
            building: col(0.16, 0.28, 0.36),
            trim_a: col(0.36, 0.92, 0.96),
            trim_b: col(0.28, 0.58, 1.0),
            trim_c: col(0.68, 0.88, 1.0),
            trim_white: col(0.86, 0.96, 1.0),
            grid_base: col(0.040, 0.070, 0.10),
            grid_minor: col(0.070, 0.120, 0.17),
            grid_major: col(0.18, 0.50, 0.66),
            orb_core: col(0.66, 0.98, 1.0),
        },
        MapId::OldArena => Theme {
            sky_top: col(0.010, 0.016, 0.045),
            sky_horizon: col(0.050, 0.090, 0.200),
            sky_ground_bottom: col(0.010, 0.016, 0.032),
            sky_ground_horizon: col(0.040, 0.072, 0.150),
            fog: col(0.055, 0.10, 0.22),
            fog_density: 0.0050,
            ambient: col(0.16, 0.23, 0.42),
            ambient_energy: 0.78,
            sun: col(0.62, 0.80, 1.0),
            sun_energy: 0.98,
            fill: col(0.20, 0.42, 0.80),
            fill_energy: 0.34,
            outer: col(0.012, 0.018, 0.035),
            wall: col(0.055, 0.080, 0.145),
            container: col(0.060, 0.170, 0.260),
            crate_col: col(0.13, 0.17, 0.25),
            barrier: col(0.09, 0.125, 0.20),
            pillar: col(0.060, 0.085, 0.150),
            core: col(0.050, 0.070, 0.135),
            platform: col(0.13, 0.18, 0.29),
            building: col(0.10, 0.145, 0.23),
            trim_a: col(0.15, 0.85, 1.0),
            trim_b: col(0.20, 0.52, 1.0),
            trim_c: col(0.42, 0.74, 1.0),
            trim_white: col(0.84, 0.94, 1.0),
            grid_base: col(0.035, 0.055, 0.11),
            grid_minor: col(0.060, 0.095, 0.19),
            grid_major: col(0.12, 0.28, 0.56),
            orb_core: col(0.35, 0.95, 1.0),
        },
    }
}

pub struct EnemyVis {
    pub root: Gd<Node3D>,
    pub body: Gd<MeshInstance3D>,
    pub head: Gd<MeshInstance3D>,
    pub body_mat: Gd<StandardMaterial3D>,
    pub head_mat: Gd<StandardMaterial3D>,
}

pub struct PlayerVis {
    pub root: Gd<Node3D>,
    pub body_mat: Gd<StandardMaterial3D>,
    pub head_mat: Gd<StandardMaterial3D>,
    pub body_albedo: Color,
    pub flash_on: bool,
}

pub struct Fx {
    pub node: Gd<MeshInstance3D>,
    pub vel: Vector3,
    pub age: f32,
    pub life: f32,
    pub gravity: f32,
    pub base_scale: Vector3,
    pub spin: Vector3,
}

pub struct World {
    pub cam: Gd<Camera3D>,
    pub root: Gd<Node3D>,
    /// Static geometry for the active map. Rebuilt by `apply_map`.
    static_root: Option<Gd<Node3D>>,
    world_env: Gd<WorldEnvironment>,
    sun: Gd<DirectionalLight3D>,
    fill: Gd<DirectionalLight3D>,
    pub enemies_root: Gd<Node3D>,
    pub players_root: Gd<Node3D>,
    pub fx_root: Gd<Node3D>,
    // shared unit meshes
    unit_box: Gd<Mesh>,
    unit_sphere: Gd<Mesh>,
    unit_capsule: Gd<Mesh>,
    torus_pad: Gd<Mesh>,
    torus_orb_a: Gd<Mesh>,
    torus_orb_b: Gd<Mesh>,
    // static materials
    mat_wall: Gd<StandardMaterial3D>,
    mat_container: Gd<StandardMaterial3D>,
    mat_crate: Gd<StandardMaterial3D>,
    mat_barrier: Gd<StandardMaterial3D>,
    mat_pillar: Gd<StandardMaterial3D>,
    mat_core: Gd<StandardMaterial3D>,
    mat_platform: Gd<StandardMaterial3D>,
    mat_building: Gd<StandardMaterial3D>,
    trim_cyan: Gd<StandardMaterial3D>,
    trim_magenta: Gd<StandardMaterial3D>,
    trim_orange: Gd<StandardMaterial3D>,
    trim_white: Gd<StandardMaterial3D>,
    // fx materials by kind
    fx_mats: HashMap<u8, Gd<StandardMaterial3D>>,
    // dynamic visuals
    pub enemy_vis: HashMap<u32, EnemyVis>,
    pub player_vis: HashMap<u32, PlayerVis>,
    pub fx: Vec<Fx>,
    // center orb
    center_orb: Option<Gd<Node3D>>,
    pub visual_time: f32,
    pub orbit_time: f32,
    pub active_map: MapId,
}

impl World {
    pub fn new(parent: &mut Gd<Control>, map: &MapDef) -> World {
        let unit_box = unit_box(Vector3::new(1.0, 1.0, 1.0));
        let unit_sphere = sphere_mesh(1.0, 24, 14);
        let unit_capsule: Gd<Mesh> = {
            let mut cap = CapsuleMesh::new_gd();
            cap.set_radius(BODY_RADIUS);
            cap.set_height(BODY_HEIGHT);
            cap.set_radial_segments(24);
            cap.set_rings(6);
            cap.upcast()
        };
        let torus_pad = torus_mesh(0.62, 0.74, 36, 10);
        let torus_orb_a = torus_mesh(1.55, 1.68, 48, 12);
        let torus_orb_b = torus_mesh(1.15, 1.25, 48, 12);

        // Materials are recoloured per map in `apply_theme`.
        let mat_wall = std_mat(col(0.14, 0.18, 0.26), 0.82, 0.10);
        let mat_container = std_mat(col(0.08, 0.22, 0.38), 0.68, 0.18);
        let mat_crate = std_mat(col(0.20, 0.28, 0.42), 0.86, 0.05);
        let mat_barrier = std_mat(col(0.15, 0.22, 0.34), 0.74, 0.16);
        let mat_pillar = std_mat(col(0.105, 0.145, 0.24), 0.72, 0.16);
        let mat_core = std_mat(col(0.085, 0.12, 0.22), 0.62, 0.22);
        let mat_platform = std_mat(col(0.25, 0.34, 0.50), 0.80, 0.10);
        let mat_building = std_mat(col(0.18, 0.24, 0.36), 0.82, 0.10);
        let trim_cyan = std_mat(col(0.28, 0.84, 1.0), 0.48, 0.08);
        let trim_magenta = std_mat(col(0.28, 0.56, 1.0), 0.48, 0.08);
        let trim_orange = std_mat(col(0.62, 0.84, 1.0), 0.50, 0.08);
        let trim_white = std_mat(col(0.86, 0.94, 1.0), 0.46, 0.06);

        let mut fx_mats: HashMap<u8, Gd<StandardMaterial3D>> = HashMap::new();
        fx_mats.insert(0, unshaded_mat(col(0.58, 0.90, 1.0)));
        fx_mats.insert(1, unshaded_mat(col(0.74, 0.88, 1.0)));
        fx_mats.insert(2, unshaded_mat(col(0.34, 0.58, 1.0)));
        fx_mats.insert(3, unshaded_mat(col(0.94, 0.97, 1.0)));
        fx_mats.insert(4, unshaded_mat(col(0.46, 0.72, 1.0)));
        fx_mats.insert(5, unshaded_mat(col(0.64, 0.94, 1.0)));

        // ---------------- Roots ----------------
        let mut root = Node3D::new_alloc();
        parent.add_child(&root);

        let enemies_root = Node3D::new_alloc();
        root.add_child(&enemies_root);
        let players_root = Node3D::new_alloc();
        root.add_child(&players_root);
        let fx_root = Node3D::new_alloc();
        root.add_child(&fx_root);

        // ---------------- Environment holder ----------------
        let world_env = WorldEnvironment::new_alloc();
        parent.add_child(&world_env);

        // ---------------- Lights (soft key + gentle fill) ----------------
        let mut sun = DirectionalLight3D::new_alloc();
        sun.set_param(LightParam::SHADOW_MAX_DISTANCE, 85.0);
        sun.set_shadow(true);
        sun.set_rotation(Vector3::new(-0.95, 0.62, 0.0));
        root.add_child(&sun);

        let mut fill = DirectionalLight3D::new_alloc();
        fill.set_shadow(false);
        fill.set_rotation(Vector3::new(-0.55, -2.35, 0.0));
        root.add_child(&fill);

        // ---------------- Camera ----------------
        let mut cam = Camera3D::new_alloc();
        cam.set_fov(70.0);
        cam.set_near(0.04);
        cam.set_far(500.0);
        parent.add_child(&cam);
        cam.make_current();

        let mut world = World {
            cam,
            root,
            static_root: None,
            world_env,
            sun,
            fill,
            enemies_root,
            players_root,
            fx_root,
            unit_box,
            unit_sphere,
            unit_capsule,
            torus_pad,
            torus_orb_a,
            torus_orb_b,
            mat_wall,
            mat_container,
            mat_crate,
            mat_barrier,
            mat_pillar,
            mat_core,
            mat_platform,
            mat_building,
            trim_cyan,
            trim_magenta,
            trim_orange,
            trim_white,
            fx_mats,
            enemy_vis: HashMap::new(),
            player_vis: HashMap::new(),
            fx: Vec::new(),
            center_orb: None,
            visual_time: 0.0,
            orbit_time: 0.0,
            active_map: map.id,
        };
        world.apply_map(map);
        world
    }

    fn apply_theme(&mut self, t: &Theme) {
        self.mat_wall.set_albedo(t.wall);
        self.mat_container.set_albedo(t.container);
        self.mat_crate.set_albedo(t.crate_col);
        self.mat_barrier.set_albedo(t.barrier);
        self.mat_pillar.set_albedo(t.pillar);
        self.mat_core.set_albedo(t.core);
        self.mat_platform.set_albedo(t.platform);
        self.mat_building.set_albedo(t.building);
        self.trim_cyan.set_albedo(t.trim_a);
        self.trim_magenta.set_albedo(t.trim_b);
        self.trim_orange.set_albedo(t.trim_c);
        self.trim_white.set_albedo(t.trim_white);

        self.sun.set_color(t.sun);
        self.sun.set_param(LightParam::ENERGY, t.sun_energy);
        self.fill.set_color(t.fill);
        self.fill.set_param(LightParam::ENERGY, t.fill_energy);
    }

    /// Rebuilds all static map geometry, lighting mood and floor for `map`.
    /// Dynamic entities/FX are cleared so the switch is clean.
    pub fn apply_map(&mut self, map: &MapDef) {
        self.clear_dynamic();
        if let Some(mut old) = self.static_root.take() {
            old.queue_free();
        }
        let mut sr = Node3D::new_alloc();
        self.root.add_child(&sr);

        let theme = theme_for(map.id);
        self.apply_theme(&theme);

        // ---------------- Environment (soft light, glow explicitly disabled) ----------------
        let mut sky_mat = ProceduralSkyMaterial::new_gd();
        sky_mat.set_sky_top_color(theme.sky_top);
        sky_mat.set_sky_horizon_color(theme.sky_horizon);
        sky_mat.set_sky_curve(0.12);
        sky_mat.set_sky_energy_multiplier(1.0);
        sky_mat.set_ground_bottom_color(theme.sky_ground_bottom);
        sky_mat.set_ground_horizon_color(theme.sky_ground_horizon);
        sky_mat.set_ground_curve(0.08);
        sky_mat.set_sun_angle_max(12.0);
        sky_mat.set_sun_curve(0.08);
        sky_mat.set_use_debanding(true);
        let mut sky = Sky::new_gd();
        sky.set_material(&sky_mat);

        let mut env = Environment::new_gd();
        env.set_background(BgMode::SKY);
        env.set_sky(&sky);
        env.set_ambient_source(AmbientSource::SKY);
        env.set_ambient_light_energy(theme.ambient_energy);
        env.set_ambient_light_sky_contribution(0.80);
        env.set_ambient_light_color(theme.ambient);
        env.set_tonemapper(ToneMapper::ACES);
        env.set_tonemap_exposure(1.0);
        env.set_tonemap_white(1.22);
        env.set_glow_enabled(false);
        env.set_fog_enabled(true);
        env.set_fog_mode(FogMode::EXPONENTIAL);
        env.set_fog_light_color(theme.fog);
        env.set_fog_light_energy(0.9);
        env.set_fog_density(theme.fog_density);
        env.set_fog_sky_affect(0.35);
        env.set_fog_aerial_perspective(0.2);
        self.world_env.set_environment(&env);

        // ---------------- Floor ----------------
        let mut floor_mat = StandardMaterial3D::new_gd();
        floor_mat.set_albedo(Color::from_rgba(1.0, 1.0, 1.0, 1.0));
        floor_mat.set_roughness(0.80);
        floor_mat.set_metallic(0.14);
        floor_mat.set_uv1_scale(Vector3::new(19.0, 19.0, 1.0));
        floor_mat.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS);
        if let Some(tex) = grid_texture(theme.grid_base, theme.grid_minor, theme.grid_major) {
            floor_mat.set_texture(TextureParam::ALBEDO, &tex);
        } else {
            floor_mat.set_albedo(theme.grid_base);
        }
        let mut plane = godot::classes::PlaneMesh::new_gd();
        plane.set_size(Vector2::new(80.0, 80.0));
        let plane_mesh: Gd<Mesh> = plane.upcast();
        let mut floor_node = MeshInstance3D::new_alloc();
        floor_node.set_mesh(Some(&plane_mesh));
        floor_node.set_material_override(Some(&floor_mat));
        sr.add_child(&floor_node);

        // Outer dark ground far beyond the walls.
        let mut outer_plane = godot::classes::PlaneMesh::new_gd();
        outer_plane.set_size(Vector2::new(420.0, 420.0));
        let outer_mesh: Gd<Mesh> = outer_plane.upcast();
        let outer_mat = std_mat(theme.outer, 0.95, 0.0);
        let mut outer_node = MeshInstance3D::new_alloc();
        outer_node.set_mesh(Some(&outer_mesh));
        outer_node.set_material_override(Some(&outer_mat));
        outer_node.set_position(Vector3::new(0.0, -0.06, 0.0));
        sr.add_child(&outer_node);

        // ---------------- Perimeter walls ----------------
        let wh = 6.0f32;
        let wall_mat = std_mat(col(theme.wall.r * 0.72, theme.wall.g * 0.72, theme.wall.b * 0.72), 0.80, 0.15);
        for &sx in &[-1.0f32, 1.0] {
            add_mesh(&mut sr, &self.unit_box, &wall_mat, Vector3::new(sx * 36.7, wh * 0.5, 0.0), Vector3::new(1.4, wh, 76.0));
            add_mesh(&mut sr, &self.unit_box, &self.trim_cyan, Vector3::new(sx * 35.94, 4.55, 0.0), Vector3::new(0.06, 0.12, 71.0));
            add_mesh(&mut sr, &self.unit_box, &self.trim_magenta, Vector3::new(sx * 35.96, 0.55, 0.0), Vector3::new(0.05, 0.07, 71.0));
            let mut z = -31.5f32;
            while z <= 31.5 {
                add_mesh(&mut sr, &self.unit_box, &self.mat_pillar, Vector3::new(sx * 35.55, 3.1, z), Vector3::new(0.42, 6.2, 0.72));
                add_mesh(&mut sr, &self.unit_box, &self.trim_cyan, Vector3::new(sx * 35.34, 4.75, z), Vector3::new(0.08, 0.20, 0.78));
                z += 9.0;
            }
        }
        for &sz in &[-1.0f32, 1.0] {
            add_mesh(&mut sr, &self.unit_box, &wall_mat, Vector3::new(0.0, wh * 0.5, sz * 36.7), Vector3::new(76.0, wh, 1.4));
            add_mesh(&mut sr, &self.unit_box, &self.trim_cyan, Vector3::new(0.0, 4.55, sz * 35.94), Vector3::new(71.0, 0.12, 0.06));
            add_mesh(&mut sr, &self.unit_box, &self.trim_magenta, Vector3::new(0.0, 0.55, sz * 35.96), Vector3::new(71.0, 0.07, 0.05));
            let mut x = -31.5f32;
            while x <= 31.5 {
                add_mesh(&mut sr, &self.unit_box, &self.mat_pillar, Vector3::new(x, 3.1, sz * 35.55), Vector3::new(0.72, 6.2, 0.42));
                add_mesh(&mut sr, &self.unit_box, &self.trim_cyan, Vector3::new(x, 4.75, sz * 35.34), Vector3::new(0.78, 0.20, 0.08));
                x += 9.0;
            }
        }
        for &sx in &[-1.0f32, 1.0] {
            for &sz in &[-1.0f32, 1.0] {
                add_mesh(&mut sr, &self.unit_box, &self.mat_pillar, Vector3::new(sx * 35.6, 3.3, sz * 35.6), Vector3::new(1.3, 6.6, 1.3));
                add_mesh(&mut sr, &self.unit_box, &self.trim_magenta, Vector3::new(sx * 35.6, 6.05, sz * 35.6), Vector3::new(1.42, 0.22, 1.42));
            }
        }

        // ---------------- Map obstacles ----------------
        for o in &map.solids {
            self.build_obstacle(&mut sr, o);
        }

        // ---------------- Center landmark orb ----------------
        let orb_h = match map.id {
            MapId::Sandstone => 4.4,
            MapId::FrostPort => 4.8,
            MapId::Foundry => 5.5,
            MapId::SkyGarden => 5.6,
            MapId::OldArena => 5.3,
        };
        let mut orb = Node3D::new_alloc();
        orb.set_position(Vector3::new(0.0, orb_h, 0.0));
        let orb_core_mat = unshaded_mat(theme.orb_core);
        add_mesh(&mut orb, &self.unit_sphere, &orb_core_mat, Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.42, 0.42, 0.42));
        add_mesh_rot(&mut orb, &self.torus_orb_a, &self.trim_magenta, Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 1.0), Vector3::new(1.08, 0.0, 0.25));
        add_mesh_rot(&mut orb, &self.torus_orb_b, &self.trim_white, Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 1.0), Vector3::new(0.35, 0.4, 1.02));
        sr.add_child(&orb);
        self.center_orb = Some(orb);

        // ---------------- Spawn pads ----------------
        for sp in &map.player_spawns {
            add_mesh(&mut sr, &self.torus_pad, &self.trim_cyan, Vector3::new(sp.x, sp.y + 0.055, sp.z), Vector3::new(1.0, 0.55, 1.0));
        }

        self.static_root = Some(sr);
        self.active_map = map.id;
    }

    fn build_obstacle(&mut self, parent: &mut Gd<Node3D>, o: &Obstacle) {
        let (base, accent) = match o.style {
            0 => (self.mat_wall.clone(), self.trim_cyan.clone()),
            1 => (self.mat_container.clone(), self.trim_magenta.clone()),
            2 => (self.mat_crate.clone(), self.trim_orange.clone()),
            3 => (self.mat_barrier.clone(), self.trim_cyan.clone()),
            4 => (self.mat_pillar.clone(), self.trim_magenta.clone()),
            5 => (self.mat_core.clone(), self.trim_cyan.clone()),
            6 => (self.mat_platform.clone(), self.trim_cyan.clone()),
            7 => (self.mat_building.clone(), self.trim_cyan.clone()),
            _ => (self.mat_core.clone(), self.trim_cyan.clone()),
        };
        let cx = o.cx;
        let cz = o.cz;
        let hx = o.hx;
        let hz = o.hz;
        let h = o.h;
        let w = hx * 2.0;
        let d = hz * 2.0;
        add_mesh(parent, &self.unit_box, &base, Vector3::new(cx, h * 0.5, cz), Vector3::new(w, h, d));
        match o.style {
            0 => {
                // Wall: cap + end strips.
                add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, h + 0.02, cz), Vector3::new(w + 0.08, 0.10, d + 0.08));
                if hx >= hz {
                    for &s in &[-1.0f32, 1.0] {
                        add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx + s * (hx - 0.28).max(0.0), h * 0.5, cz), Vector3::new(0.14, h * 0.82, d + 0.06));
                    }
                } else {
                    for &s in &[-1.0f32, 1.0] {
                        add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, h * 0.5, cz + s * (hz - 0.28).max(0.0)), Vector3::new(w + 0.06, h * 0.82, 0.14));
                    }
                }
            }
            1 => {
                // Container: top cap + two horizontal bands + center seam.
                add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, h + 0.02, cz), Vector3::new(w + 0.08, 0.12, d + 0.08));
                for &y in &[0.62f32, 1.95f32] {
                    if y < h - 0.08 {
                        add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, y, cz), Vector3::new(w + 0.06, 0.12, d + 0.06));
                    }
                }
                add_mesh(parent, &self.unit_box, &self.trim_white, Vector3::new(cx, h * 0.5, cz), Vector3::new(0.18, h * 0.72, d + 0.07));
            }
            2 => {
                // Crate: horizontal straps + top rim.
                add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, h * 0.55, cz), Vector3::new(w + 0.05, 0.12, d + 0.05));
                add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, (h - 0.10).max(0.05), cz), Vector3::new(w + 0.05, 0.09, d + 0.05));
                add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, h + 0.015, cz), Vector3::new(w + 0.03, 0.04, d + 0.03));
            }
            3 => {
                // Barrier: bright stripes.
                for &y in &[0.34f32, 0.98f32] {
                    if y < h - 0.04 {
                        add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, y, cz), Vector3::new(w + 0.05, 0.12, d + 0.05));
                    }
                }
            }
            4 => {
                // Tower / pillar: corner strips + beacon cap.
                for &sx in &[-1.0f32, 1.0] {
                    for &sz in &[-1.0f32, 1.0] {
                        add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx + sx * hx, h * 0.5, cz + sz * hz), Vector3::new(0.13, h * 0.90, 0.13));
                    }
                }
                add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, h + 0.03, cz), Vector3::new(w + 0.16, 0.15, d + 0.16));
                add_mesh(parent, &self.unit_box, &self.trim_white, Vector3::new(cx, h + 0.13, cz), Vector3::new(w * 0.45, 0.07, d * 0.45));
            }
            5 => {
                // Center core.
                for &sx in &[-1.0f32, 1.0] {
                    for &sz in &[-1.0f32, 1.0] {
                        add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx + sx * hx, h * 0.5, cz + sz * hz), Vector3::new(0.15, h * 0.92, 0.15));
                    }
                }
                add_mesh(parent, &self.unit_box, &self.trim_magenta, Vector3::new(cx, h + 0.05, cz), Vector3::new(w + 0.28, 0.16, d + 0.28));
                if h > 1.3 {
                    add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, 1.25, cz), Vector3::new(w + 0.10, 0.12, d + 0.10));
                }
                if h > 2.1 {
                    add_mesh(parent, &self.unit_box, &self.trim_magenta, Vector3::new(cx, 2.0, cz), Vector3::new(w + 0.10, 0.10, d + 0.10));
                }
            }
            6 => {
                // Raised platform: thin inlaid border strips on the top surface.
                let top = h + 0.012;
                let strip_h = 0.030;
                let strip_w = 0.075;
                let inset = 0.10f32;
                if hx > inset + strip_w {
                    for &s in &[-1.0f32, 1.0] {
                        add_mesh(
                            parent,
                            &self.unit_box,
                            &accent,
                            Vector3::new(cx + s * (hx - inset), top, cz),
                            Vector3::new(strip_w, strip_h, (d - inset * 2.0).max(0.1)),
                        );
                    }
                }
                if hz > inset + strip_w {
                    for &s in &[-1.0f32, 1.0] {
                        add_mesh(
                            parent,
                            &self.unit_box,
                            &accent,
                            Vector3::new(cx, top, cz + s * (hz - inset)),
                            Vector3::new((w - inset * 2.0).max(0.1), strip_h, strip_w),
                        );
                    }
                }
            }
            7 => {
                // Building: corner pilasters, belt courses, roof lip.
                for &sx in &[-1.0f32, 1.0] {
                    for &sz in &[-1.0f32, 1.0] {
                        add_mesh(
                            parent,
                            &self.unit_box,
                            &accent,
                            Vector3::new(cx + sx * (hx - 0.05), h * 0.5, cz + sz * (hz - 0.05)),
                            Vector3::new(0.18, h * 0.94, 0.18),
                        );
                    }
                }
                for &y in &[1.45f32, 3.15f32] {
                    if y < h - 0.2 {
                        add_mesh(parent, &self.unit_box, &self.trim_white, Vector3::new(cx, y, cz), Vector3::new(w + 0.06, 0.10, d + 0.06));
                    }
                }
                add_mesh(parent, &self.unit_box, &self.trim_orange, Vector3::new(cx, h + 0.07, cz), Vector3::new(w + 0.22, 0.15, d + 0.22));
            }
            _ => {}
        }
    }

    // ------------------------- Camera -------------------------

    pub fn camera_menu(&mut self, _t: f32) {
        // High orbit above the arena: keeps every roof well below the frame
        // so nearby buildings never block the menu backdrop as a pale slab.
        let t = self.orbit_time;
        let a = t * 0.050 + 0.65;
        let r = 25.5;
        let y = 25.0 + (t * 0.09).sin() * 1.1;
        let pos = Vector3::new(a.sin() * r, y, a.cos() * r);
        self.cam.set_position(pos);
        self.cam.look_at(Vector3::new(0.0, 1.4, 0.0));
        self.cam.set_fov(58.0);
    }

    pub fn camera_fps(&mut self, pos: Vector3, yaw: f32, pitch: f32, fov: f32) {
        self.cam.set_position(pos);
        self.cam.set_rotation(Vector3::new(pitch, yaw, 0.0));
        self.cam.set_fov(fov);
    }

    pub fn animate(&mut self, dt: f32) {
        self.visual_time += dt;
        self.orbit_time += dt;
        if let Some(orb) = &mut self.center_orb {
            let a = self.visual_time * 0.55;
            orb.set_rotation(Vector3::new(0.0, a, 0.0));
        }
    }

    // ------------------------- Dynamic visuals -------------------------

    pub fn clear_dynamic(&mut self) {
        for (_, v) in self.enemy_vis.drain() {
            let mut r = v.root;
            r.queue_free();
        }
        for (_, v) in self.player_vis.drain() {
            let mut r = v.root;
            r.queue_free();
        }
        for f in self.fx.drain(..) {
            let mut n = f.node;
            n.queue_free();
        }
    }

    fn ensure_enemy_vis(&mut self, id: u32) {
        if self.enemy_vis.contains_key(&id) {
            return;
        }
        let mut root = Node3D::new_alloc();
        self.enemies_root.add_child(&root);
        let body_mat = std_mat(col(0.075, 0.38, 0.82), 0.42, 0.30);
        let head_mat = std_mat(col(0.78, 0.92, 1.0), 0.36, 0.18);
        let body = add_mesh(&mut root, &self.unit_capsule, &body_mat, Vector3::new(0.0, BODY_HEIGHT * 0.5, 0.0), Vector3::new(1.0, 1.0, 1.0));
        let head = add_mesh(&mut root, &self.unit_sphere, &head_mat, Vector3::new(0.0, HEAD_CENTER_Y, 0.0), Vector3::new(HEAD_RADIUS, HEAD_RADIUS, HEAD_RADIUS));
        self.enemy_vis.insert(id, EnemyVis { root, body, head, body_mat, head_mat });
    }

    pub fn sync_enemies(&mut self, enemies: &[crate::sim::Enemy]) {
        let t = self.visual_time;
        for e in enemies {
            self.ensure_enemy_vis(e.id);
        }
        // Hide visuals of enemies that are no longer in the list
        let ids: Vec<u32> = self.enemy_vis.keys().copied().collect();
        for id in ids {
            if !enemies.iter().any(|e| e.id == id) {
                if let Some(mut v) = self.enemy_vis.remove(&id) {
                    v.root.queue_free();
                }
            }
        }
        for e in enemies {
            let Some(v) = self.enemy_vis.get_mut(&e.id) else { continue };
            let s = e.scale;
            if !e.alive {
                v.root.set_visible(false);
                continue;
            }
            v.root.set_visible(true);
            let hover = (t * 2.1 + e.id as f32 * 1.7).sin() * 0.035 * s;
            v.root.set_position(Vector3::new(e.pos.x, e.pos.y + hover, e.pos.z));
            let a = e.spawn_anim.clamp(0.0, 1.0);
            let pop = 1.0 - (1.0 - a) * (1.0 - a) * (1.0 - a);
            let mut sc = 0.25 + 0.75 * pop;
            if a > 0.72 {
                let k = (a - 0.72) / 0.28;
                sc += (k * std::f32::consts::PI).sin() * 0.10;
            }
            let bs = s * sc;
            let hr = HEAD_RADIUS * bs;
            v.body.set_scale(Vector3::new(bs, bs, bs));
            v.body.set_position(Vector3::new(0.0, BODY_HEIGHT * 0.5 * bs, 0.0));
            v.head.set_scale(Vector3::new(hr, hr, hr));
            v.head.set_position(Vector3::new(0.0, HEAD_CENTER_Y * bs, 0.0));
            if e.flash > 0.0 {
                v.body_mat.set_albedo(col(0.98, 0.98, 0.98));
                v.head_mat.set_albedo(col(0.98, 0.98, 0.98));
            } else {
                if e.hp <= 40 {
                    v.body_mat.set_albedo(col(0.26, 0.34, 0.88));
                } else {
                    v.body_mat.set_albedo(col(0.075, 0.38, 0.82));
                }
                v.head_mat.set_albedo(col(0.78, 0.92, 1.0));
            }
        }
    }

    fn palette_color(id: u32) -> (f32, f32, f32) {
        const PALETTE: [(f32, f32, f32); 8] = [
            (0.20, 0.70, 1.0),
            (0.36, 0.56, 1.0),
            (0.44, 0.86, 0.96),
            (0.64, 0.82, 1.0),
            (0.28, 0.52, 0.94),
            (0.52, 0.92, 1.0),
            (0.32, 0.64, 1.0),
            (0.74, 0.88, 1.0),
        ];
        PALETTE[(id as usize) % PALETTE.len()]
    }

    fn ensure_player_vis(&mut self, id: u32) {
        if self.player_vis.contains_key(&id) {
            return;
        }
        let (r, g, b) = Self::palette_color(id);
        let mut root = Node3D::new_alloc();
        self.players_root.add_child(&root);
        // Soft-lit spectral body + large pale head: readable without any glow.
        let body_albedo = col(r * 0.62, g * 0.62, b * 0.62);
        let body_mat = std_mat(body_albedo, 0.48, 0.22);
        let head_mat = std_mat(col(0.90, 0.93, 0.97), 0.38, 0.15);
        let ring_mat = std_mat(col(r * 0.42, g * 0.42, b * 0.42), 0.55, 0.30);
        // Body capsule (feet at y=0, top at BODY_HEIGHT).
        let _ = add_mesh(&mut root, &self.unit_capsule, &body_mat, Vector3::new(0.0, BODY_HEIGHT * 0.5, 0.0), Vector3::new(1.0, 1.0, 1.0));
        // Large head sphere sitting on the shoulders.
        let _ = add_mesh(
            &mut root,
            &self.unit_sphere,
            &head_mat,
            Vector3::new(0.0, HEAD_CENTER_Y, 0.0),
            Vector3::new(HEAD_RADIUS, HEAD_RADIUS, HEAD_RADIUS),
        );
        let _ = add_mesh(&mut root, &self.torus_pad, &ring_mat, Vector3::new(0.0, 0.05, 0.0), Vector3::new(0.9, 0.55, 0.9));
        self.player_vis.insert(
            id,
            PlayerVis { root, body_mat, head_mat, body_albedo, flash_on: false },
        );
    }

    pub fn sync_players(&mut self, players: &BTreeMap<u32, PlayerState>, my_id: u32) {
        let t = self.visual_time;
        for (&id, p) in players.iter() {
            if id == my_id {
                continue;
            }
            self.ensure_player_vis(id);
            let (r, g, b) = Self::palette_color(id);
            let base_albedo = if p.hp <= 40 {
                col((r + 1.0) * 0.5, (g + 1.0) * 0.5, (b + 1.0) * 0.5)
            } else {
                col(r * 0.62, g * 0.62, b * 0.62)
            };
            let alive = p.alive;
            let flash = p.flash > 0.0;
            let invuln = p.invuln > 0.0;
            let pos = Vector3::new(p.pos.x, p.pos.y, p.pos.z);
            let yaw = p.yaw;
            let Some(v) = self.player_vis.get_mut(&id) else { continue };
            if !alive {
                v.root.set_visible(false);
                continue;
            }
            v.root.set_position(pos);
            v.root.set_rotation(Vector3::new(0.0, yaw, 0.0));
            // Respawn protection blinks gently; hit flash turns the target bright.
            let blink = invuln && (t * 14.0).sin() > 0.15;
            v.root.set_visible(!blink);
            v.flash_on = flash;
            v.body_mat.set_albedo(if flash { col(0.98, 0.98, 0.98) } else { base_albedo });
            v.head_mat.set_albedo(if flash { col(1.0, 1.0, 1.0) } else { col(0.90, 0.93, 0.97) });
        }
        let ids: Vec<u32> = self.player_vis.keys().copied().collect();
        for id in ids {
            let keep = id != my_id && players.contains_key(&id);
            if !keep {
                if let Some(mut v) = self.player_vis.remove(&id) {
                    v.root.queue_free();
                }
            }
        }
    }

    // ------------------------- FX -------------------------

    pub fn spawn_burst(&mut self, pos: Vector3, color_kind: u8, count: usize, speed: f32) {
        let mut seed = (pos.x * 131.0 + pos.y * 733.0 + pos.z * 977.0 + self.visual_time * 53.0).abs() as u32 + 0x9E37_79B9;
        let next = |s: &mut u32| -> f32 {
            *s ^= *s << 13;
            *s ^= *s >> 17;
            *s ^= *s << 5;
            (*s as f32 / u32::MAX as f32) * 2.0 - 1.0
        };
        let mat = self.fx_mats.get(&color_kind).cloned().unwrap_or_else(|| self.fx_mats[&3].clone());
        for _ in 0..count {
            let dx = next(&mut seed);
            let dy = next(&mut seed) * 0.8 + 0.35;
            let dz = next(&mut seed);
            let l = (dx * dx + dy * dy + dz * dz).sqrt().max(0.001);
            let sp = speed * (0.45 + 0.55 * (next(&mut seed).abs()));
            let vel = Vector3::new(dx / l * sp, dy / l * sp, dz / l * sp);
            let mut node = MeshInstance3D::new_alloc();
            node.set_mesh(Some(&self.unit_box));
            node.set_material_override(Some(&mat));
            node.set_position(pos);
            let s = 0.045 + 0.055 * next(&mut seed).abs();
            let base = Vector3::new(s, s, s);
            node.set_scale(base);
            node.set_rotation(Vector3::new(next(&mut seed) * 3.0, next(&mut seed) * 3.0, next(&mut seed) * 3.0));
            self.fx_root.add_child(&node);
            let spin = Vector3::new(next(&mut seed) * 9.0, next(&mut seed) * 9.0, next(&mut seed) * 9.0);
            self.fx.push(Fx {
                node,
                vel,
                age: 0.0,
                life: 0.32 + 0.28 * next(&mut seed).abs(),
                gravity: 9.5,
                base_scale: base,
                spin,
            });
        }
    }

    pub fn update_fx(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.fx.len() {
            let f = &mut self.fx[i];
            f.age += dt;
            let k = (f.age / f.life).clamp(0.0, 1.0);
            if f.age >= f.life {
                let mut n = f.node.clone();
                n.queue_free();
                self.fx.remove(i);
                continue;
            }
            f.vel.y -= f.gravity * dt;
            let step = f.vel * dt;
            let pos = f.node.get_position();
            f.node.set_position(Vector3::new(pos.x + step.x, pos.y + step.y, pos.z + step.z));
            let s = (1.0 - k) * (1.0 - k);
            let sc = Vector3::new(f.base_scale.x * s, f.base_scale.y * s, f.base_scale.z * s);
            f.node.set_scale(sc);
            let rot = f.node.get_rotation();
            let r = f.spin * dt;
            f.node.set_rotation(Vector3::new(rot.x + r.x, rot.y + r.y, rot.z + r.z));
            i += 1;
        }
    }
}
