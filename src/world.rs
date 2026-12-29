use crate::map::{MapDef, MapId, Obstacle};
pub mod hall;
use crate::sim::PlayerState;
use godot::classes::base_material_3d::{Feature as MatFeature, ShadingMode, TextureFilter, TextureParam};
use godot::classes::directional_light_3d::ShadowMode as DirShadowMode;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{Material, MultiMesh, MultiMeshInstance3D};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::environment::{AmbientSource, BgMode, FogMode, ToneMapper};
use godot::classes::image::Format;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::{
    Camera3D, CapsuleMesh, Control, DirectionalLight3D, Environment, Image, ImageTexture, Mesh, MeshInstance3D, Node3D,
    OmniLight3D, ProceduralSkyMaterial, Sky, SphereMesh, StandardMaterial3D, TorusMesh, WorldEnvironment,
};
use godot::prelude::*;
use std::collections::{BTreeMap, HashMap};

use crate::sim::{BODY_HEIGHT, BODY_RADIUS, CROUCH_BODY_HEIGHT, CROUCH_HEAD_CENTER_Y, HEAD_CENTER_Y, HEAD_RADIUS};

fn col(r: f32, g: f32, b: f32) -> Color {
    Color::from_rgba(r, g, b, 1.0)
}

/// Soft lit material: plain albedo under the arena's gentle lighting.
pub fn std_mat(albedo: Color, roughness: f32, metallic: f32) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_albedo(albedo);
    m.set_roughness(roughness);
    m.set_metallic(metallic);
    m
}

/// Adds a self-illumination channel on top of lit shading. Works in GL
/// Compatibility without glow/HDR, so trims and targets read as neon.
fn enable_emission(m: &mut Gd<StandardMaterial3D>, color: Color, energy: f32) {
    m.set_feature(MatFeature::EMISSION, true);
    m.set_emission(color);
    m.set_emission_energy_multiplier(energy);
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

// Collapse the static unit boxes by material. Leave the floor, dynamic objects
// and animated orb as separate nodes. Narrow illuminated strips don't cast shadows.
fn batch_boxes(parent: &mut Gd<Node3D>, unit: &Gd<Mesh>) {
    let mut groups: HashMap<InstanceId, (Gd<Material>, Vec<Transform3D>)> = HashMap::new();
    for child in parent.get_children().iter_shared() {
        let Ok(mut node) = child.try_cast::<MeshInstance3D>() else { continue };
        if node.get_mesh().as_ref() != Some(unit) { continue; }
        let Some(mat) = node.get_material_override() else { continue };
        groups.entry(mat.instance_id()).or_insert_with(|| (mat, Vec::new())).1.push(node.get_transform());
        parent.remove_child(&node);
        node.queue_free();
    }
    for (mat, transforms) in groups.into_values() {
        let mut batch = MultiMesh::new_gd();
        batch.set_transform_format(TransformFormat::TRANSFORM_3D);
        batch.set_mesh(unit);
        batch.set_instance_count(transforms.len() as i32);
        for (i,t) in transforms.into_iter().enumerate() {
            batch.set_instance_transform(i as i32, t);
        }
        let mut instance = MultiMeshInstance3D::new_alloc();
        instance.set_multimesh(&batch);
        instance.set_material_override(&mat);
        if mat.try_cast::<StandardMaterial3D>().is_ok_and(|m| m.get_feature(MatFeature::EMISSION)) {
            instance.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        }
        parent.add_child(&instance);
    }
}

fn grid_texture(base: Color, minor: Color, major: Color) -> Option<Gd<ImageTexture>> {
    // 512 px tile: 64 px minor cells (0.53 m on the floor) and 256 px major
    // cells (2.1 m), with a 32 px sub-grid, per-panel shade and fine grain.
    let size = 512i32;
    let mut pixels = Vec::with_capacity((size*size*4) as usize);
    let grain = |x: i32, y: i32| -> f32 {
        let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    for y in 0..size {
        for x in 0..size {
            // 64 px panels vary slightly in brightness, like inlaid plates.
            let cell = ((x / 64) * 7 + (y / 64) * 13 + ((x / 64) ^ (y / 64))) as u32;
            let panel = ((cell.wrapping_mul(37) % 11) as f32 / 11.0 - 0.5) * 0.11;
            let g = (grain(x, y) - 0.5) * 0.06;
            let shade = 1.0 + panel + g;
            let mut c = Color::from_rgba(base.r * shade, base.g * shade, base.b * shade, 1.0);
            // 32 px sub-grid: faint seam.
            if x % 32 == 0 || y % 32 == 0 {
                c = c.lerp(minor, 0.20);
            }
            // 64 px minor line with a soft shoulder on both sides.
            let dx64 = x % 64;
            let dy64 = y % 64;
            if dx64 == 0 || dy64 == 0 {
                c = minor;
            } else if dx64 == 1 || dy64 == 1 || dx64 == 63 || dy64 == 63 {
                c = c.lerp(minor, 0.32);
            }
            // 256 px major line: 2 px core and a broad soft shoulder.
            let dx256 = x % 256;
            let dy256 = y % 256;
            if dx256 <= 1 || dy256 <= 1 {
                c = major;
            } else if dx256 <= 3 || dy256 <= 3 || dx256 == 255 || dy256 == 255 {
                c = c.lerp(major, 0.45);
            }
            pixels.extend_from_slice(&[(c.r*255.0).round() as u8, (c.g*255.0).round() as u8, (c.b*255.0).round() as u8, 255]);
        }
    }
    let mut img = Image::create_from_data(size,size,false,Format::RGBA8,&PackedByteArray::from(pixels.as_slice()))?;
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
        MapId::Dust2 => Theme {
            // Dusk over sandstone: deep cobalt sky, steel-blue walls, cyan trim.
            sky_top: col(0.012, 0.020, 0.058),
            sky_horizon: col(0.16, 0.28, 0.50),
            sky_ground_bottom: col(0.012, 0.018, 0.038),
            sky_ground_horizon: col(0.075, 0.13, 0.25),
            fog: col(0.10, 0.17, 0.32),
            fog_density: 0.0040,
            ambient: col(0.19, 0.27, 0.43),
            ambient_energy: 0.74,
            sun: col(0.80, 0.90, 1.0),
            sun_energy: 1.04,
            fill: col(0.24, 0.46, 0.90),
            fill_energy: 0.34,
            outer: col(0.012, 0.018, 0.036),
            wall: col(0.24, 0.31, 0.46),
            container: col(0.09, 0.24, 0.44),
            crate_col: col(0.21, 0.29, 0.44),
            barrier: col(0.16, 0.24, 0.38),
            pillar: col(0.20, 0.28, 0.43),
            core: col(0.17, 0.25, 0.40),
            platform: col(0.26, 0.35, 0.52),
            building: col(0.19, 0.27, 0.42),
            trim_a: col(0.30, 0.86, 1.0),
            trim_b: col(0.28, 0.58, 1.0),
            trim_c: col(0.62, 0.84, 1.0),
            trim_white: col(0.86, 0.95, 1.0),
            grid_base: col(0.045, 0.065, 0.115),
            grid_minor: col(0.075, 0.115, 0.19),
            grid_major: col(0.18, 0.36, 0.62),
            orb_core: col(0.68, 0.94, 1.0),
        },
    }
}

pub struct EnemyVis {
    pub root: Gd<Node3D>,
    scale: f32,
    tint: Color,
    pub body_mat: Gd<StandardMaterial3D>,
    pub head_mat: Gd<StandardMaterial3D>,
}

pub struct PlayerVis {
    pub root: Gd<Node3D>,
    pub body: Gd<MeshInstance3D>,
    pub head: Gd<MeshInstance3D>,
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
    rim: Gd<DirectionalLight3D>,
    orb_light: Gd<OmniLight3D>,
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
    fx_pool: Vec<Gd<MeshInstance3D>>,
    // center orb
    center_orb: Option<Gd<Node3D>>,
    pub visual_time: f32,
    pub orbit_time: f32,
    pub active_map: MapId,
}

impl World {
    pub fn new(parent: &mut Gd<Control>, map: &MapDef) -> World {
        let unit_box = unit_box(Vector3::new(1.0, 1.0, 1.0));
        let unit_sphere = sphere_mesh(1.0, 36, 22);
        let unit_capsule: Gd<Mesh> = {
            let mut cap = CapsuleMesh::new_gd();
            cap.set_radius(BODY_RADIUS);
            cap.set_height(BODY_HEIGHT);
            cap.set_radial_segments(32);
            cap.set_rings(8);
            cap.upcast()
        };
        let torus_pad = torus_mesh(0.62, 0.74, 48, 14);
        let torus_orb_a = torus_mesh(1.55, 1.68, 64, 16);
        let torus_orb_b = torus_mesh(1.15, 1.25, 64, 16);

        // Materials are recoloured per map in `apply_theme`.
        let mut mat_wall = std_mat(col(0.14, 0.18, 0.26), 0.74, 0.16);
        let mut mat_container = std_mat(col(0.08, 0.22, 0.38), 0.58, 0.24);
        let mut mat_crate = std_mat(col(0.20, 0.28, 0.42), 0.68, 0.16);
        let mat_barrier = std_mat(col(0.15, 0.22, 0.34), 0.74, 0.16);
        let mat_pillar = std_mat(col(0.105, 0.145, 0.24), 0.72, 0.16);
        let mat_core = std_mat(col(0.085, 0.12, 0.22), 0.62, 0.22);
        let mat_platform = std_mat(col(0.25, 0.34, 0.50), 0.80, 0.10);
        let mut mat_building = std_mat(col(0.18, 0.24, 0.36), 0.76, 0.14);
        if let Some(texture) = grid_texture(col(0.97,0.98,1.0), col(0.79,0.84,0.90), col(0.58,0.65,0.74)) {
            use godot::classes::base_material_3d::Flags;
            for mat in [&mut mat_wall, &mut mat_building, &mut mat_container, &mut mat_crate] {
                mat.set_texture(TextureParam::ALBEDO, &texture);
                mat.set_flag(Flags::UV1_USE_TRIPLANAR, true);
                mat.set_flag(Flags::UV1_USE_WORLD_TRIPLANAR, true);
                mat.set_uv1_scale(Vector3::new(0.11,0.11,0.11));
                mat.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
            }
        }
        let mut trim_cyan = std_mat(col(0.28, 0.84, 1.0), 0.48, 0.08);
        enable_emission(&mut trim_cyan, col(0.28, 0.84, 1.0), 0.55);
        let mut trim_magenta = std_mat(col(0.28, 0.56, 1.0), 0.48, 0.08);
        enable_emission(&mut trim_magenta, col(0.28, 0.56, 1.0), 0.60);
        let mut trim_orange = std_mat(col(0.62, 0.84, 1.0), 0.50, 0.08);
        enable_emission(&mut trim_orange, col(0.62, 0.84, 1.0), 0.50);
        let mut trim_white = std_mat(col(0.86, 0.94, 1.0), 0.46, 0.06);
        enable_emission(&mut trim_white, col(0.86, 0.94, 1.0), 0.42);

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

        // ---------------- Lights (soft key + gentle fill + cool rim) ----------------
        let mut sun = DirectionalLight3D::new_alloc();
        sun.set_param(LightParam::SHADOW_MAX_DISTANCE, 85.0);
        sun.set_param(LightParam::SHADOW_BIAS, 0.04);
        sun.set_param(LightParam::SHADOW_NORMAL_BIAS, 1.2);
        sun.set_param(LightParam::SHADOW_BLUR, 1.2);
        sun.set_shadow_mode(DirShadowMode::PARALLEL_4_SPLITS);
        sun.set_blend_splits(true);
        sun.set_shadow(true);
        sun.set_rotation(Vector3::new(-0.95, 0.62, 0.0));
        root.add_child(&sun);

        let mut fill = DirectionalLight3D::new_alloc();
        fill.set_shadow(false);
        fill.set_rotation(Vector3::new(-0.55, -2.35, 0.0));
        root.add_child(&fill);

        let mut rim = DirectionalLight3D::new_alloc();
        rim.set_shadow(false);
        rim.set_rotation(Vector3::new(-0.22, 3.05, 0.0));
        root.add_child(&rim);

        // Local glow around the center orb: lights the floor and nearby walls
        // as real light instead of a post-process bloom pass.
        let mut orb_light = OmniLight3D::new_alloc();
        orb_light.set_shadow(false);
        orb_light.set_param(LightParam::RANGE, 16.0);
        orb_light.set_param(LightParam::ENERGY, 1.35);
        orb_light.set_param(LightParam::ATTENUATION, 1.4);
        orb_light.set_color(col(0.30, 0.86, 1.0));
        root.add_child(&orb_light);

        // ---------------- Camera ----------------
        let mut cam = Camera3D::new_alloc();
        cam.set_fov(70.0);
        cam.set_near(0.04);
        cam.set_far(135.0);
        parent.add_child(&cam);
        cam.make_current();

        let mut world = World {
            cam,
            root,
            static_root: None,
            world_env,
            sun,
            fill,
            rim,
            orb_light,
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
            fx_pool: Vec::new(),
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
        // Keep a highlight reserve for the target heads and impact flash.
        self.trim_cyan.set_albedo(t.trim_a.lerp(Color::BLACK, 0.32));
        self.trim_magenta.set_albedo(t.trim_b.lerp(Color::BLACK, 0.35));
        self.trim_orange.set_albedo(t.trim_c.lerp(Color::BLACK, 0.48));
        self.trim_white.set_albedo(t.trim_white.lerp(Color::BLACK, 0.48));
        self.trim_cyan.set_emission(t.trim_a);
        self.trim_magenta.set_emission(t.trim_b);
        self.trim_orange.set_emission(t.trim_c);
        self.trim_white.set_emission(t.trim_white);

        self.sun.set_color(t.sun);
        self.sun.set_param(LightParam::ENERGY, t.sun_energy * 1.10);
        self.fill.set_color(t.fill);
        self.fill.set_param(LightParam::ENERGY, t.fill_energy * 1.18);
        self.rim.set_color(t.sky_horizon.lerp(col(1.0, 1.0, 1.0), 0.55));
        self.rim.set_param(LightParam::ENERGY, 0.42);
        self.orb_light.set_color(t.trim_a);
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
        sky_mat.set_sky_curve(0.28);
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
        env.set_ambient_light_sky_contribution(0.54);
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
        floor_mat.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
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

        // ---------------- Floor inlays & distant skyline ----------------
        // Thin emissive strips just inside the walls tie the floor to the trim.
        for &s in &[-1.0f32, 1.0] {
            add_mesh(&mut sr, &self.unit_box, &self.trim_cyan, Vector3::new(0.0, 0.012, s * 34.92), Vector3::new(69.0, 0.024, 0.10));
            add_mesh(&mut sr, &self.unit_box, &self.trim_cyan, Vector3::new(s * 34.92, 0.012, 0.0), Vector3::new(0.10, 0.024, 69.0));
        }
        // Far skyline ring: dark stepped towers outside the walls give the
        // horizon parallax depth; a few carry soft self-lit caps and bands.
        let sky_mat = std_mat(col(theme.building.r * 0.40, theme.building.g * 0.40, theme.building.b * 0.42), 0.92, 0.06);
        let sky_cap_mat = {
            let mut m = std_mat(col(theme.trim_b.r * 0.45, theme.trim_b.g * 0.45, theme.trim_b.b * 0.45), 0.58, 0.10);
            enable_emission(&mut m, theme.trim_b, 0.50);
            m
        };
        for i in 0..24usize {
            let a = i as f32 / 24.0 * std::f32::consts::TAU + 0.13;
            // Clearance from the square corners as well as the four sides.
            let r = 45.0 / a.cos().abs().max(a.sin().abs()) + ((i * 7) % 9) as f32 * 0.95;
            let w = 3.2 + ((i * 5 + 1) % 7) as f32 * 0.55;
            let d = 3.2 + ((i * 3 + 2) % 5) as f32 * 0.50;
            let h = 7.0 + ((i * 11) % 13) as f32 * 1.05;
            let x = a.cos() * r;
            let z = a.sin() * r;
            let yaw = -a + std::f32::consts::FRAC_PI_2;
            add_mesh_rot(&mut sr, &self.unit_box, &sky_mat, Vector3::new(x, h * 0.5 - 0.06, z), Vector3::new(w, h, d), Vector3::new(0.0, yaw, 0.0));
            if i % 2 == 0 {
                add_mesh_rot(
                    &mut sr,
                    &self.unit_box,
                    &sky_cap_mat,
                    Vector3::new(x, h + 0.05, z),
                    Vector3::new(w + 0.12, 0.18, d + 0.12),
                    Vector3::new(0.0, yaw, 0.0),
                );
            }
            if i % 3 == 0 {
                add_mesh_rot(
                    &mut sr,
                    &self.unit_box,
                    &sky_cap_mat,
                    Vector3::new(x, h * 0.72, z),
                    Vector3::new(w + 0.08, 0.14, d + 0.08),
                    Vector3::new(0.0, yaw, 0.0),
                );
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
            MapId::Dust2 => 5.0,
        };
        let mut orb = Node3D::new_alloc();
        orb.set_position(Vector3::new(0.0, orb_h, 0.0));
        self.orb_light.set_position(Vector3::new(0.0, orb_h, 0.0));
        let orb_core_mat = unshaded_mat(theme.orb_core);
        add_mesh(&mut orb, &self.unit_sphere, &orb_core_mat, Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.42, 0.42, 0.42));
        add_mesh_rot(&mut orb, &self.torus_orb_a, &self.trim_magenta, Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 1.0), Vector3::new(1.08, 0.0, 0.25));
        add_mesh_rot(&mut orb, &self.torus_orb_b, &self.trim_white, Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 1.0), Vector3::new(0.35, 0.4, 1.02));
        add_mesh_rot(&mut orb, &self.torus_orb_b, &self.trim_cyan, Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 1.0), Vector3::new(1.25, 0.2, -0.45));
        sr.add_child(&orb);
        self.center_orb = Some(orb);

        // ---------------- Spawn pads ----------------
        for sp in &map.player_spawns {
            add_mesh(&mut sr, &self.torus_pad, &self.trim_cyan, Vector3::new(sp.x, sp.y + 0.055, sp.z), Vector3::new(1.0, 0.55, 1.0));
        }

        batch_boxes(&mut sr, &self.unit_box);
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
                add_mesh(parent, &self.unit_box, &self.mat_pillar, Vector3::new(cx, h - 0.07, cz), Vector3::new(w + 0.22, 0.14, d + 0.22));
                add_mesh(parent, &self.unit_box, &accent, Vector3::new(cx, h - 0.18, cz), Vector3::new(w + 0.12, 0.055, d + 0.12));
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
            let mut node = f.node;
            node.set_visible(false);
            self.fx_pool.push(node);
        }
    }

    fn ensure_enemy_vis(&mut self, id: u32) {
        if self.enemy_vis.contains_key(&id) {
            return;
        }
        let mut root = Node3D::new_alloc();
        self.enemies_root.add_child(&root);
        let mut body_mat = std_mat(col(0.075, 0.38, 0.82), 0.42, 0.30);
        enable_emission(&mut body_mat, col(0.075, 0.38, 0.82), 0.34);
        let mut head_mat = std_mat(col(0.78, 0.92, 1.0), 0.36, 0.18);
        enable_emission(&mut head_mat, col(0.78, 0.92, 1.0), 0.26);
        add_mesh(&mut root, &self.unit_capsule, &body_mat, Vector3::new(0.0, BODY_HEIGHT * 0.5, 0.0), Vector3::ONE);
        add_mesh(&mut root, &self.unit_sphere, &head_mat, Vector3::new(0.0, HEAD_CENTER_Y, 0.0), Vector3::ONE * HEAD_RADIUS);
        self.enemy_vis.insert(id, EnemyVis { root, scale:0.0, tint:Color::BLACK, body_mat, head_mat });
    }

    pub fn sync_enemies(&mut self, enemies: &[crate::sim::Enemy]) {
        for e in enemies {
            self.ensure_enemy_vis(e.id);
        }
        if self.enemy_vis.len() > enemies.len() {
            self.enemy_vis.retain(|id, v| {
                let keep = enemies.iter().any(|e| e.id == *id);
                if !keep { v.root.queue_free(); }
                keep
            });
        }
        for e in enemies {
            let Some(v) = self.enemy_vis.get_mut(&e.id) else { continue };
            let s = e.scale;
            if !e.alive {
                v.root.set_visible(false);
                continue;
            }
            v.root.set_visible(true);
            v.root.set_position(e.pos);
            if v.scale != s {
                v.scale = s;
                v.root.set_scale(Vector3::ONE * s);
            }
            // Animate light rather than geometry: no invisible hit area on respawn.
            let base = if e.hp <= 40 { col(0.48,0.35,0.98) } else { col(0.06,0.53,0.96) };
            let flash = (e.flash / 0.13).clamp(0.0,1.0) as f64;
            let tint = base.lerp(col(0.35,0.95,1.0), (1.0-e.spawn_anim) as f64).lerp(Color::WHITE,flash);
            if tint != v.tint {
                v.tint = tint;
                v.body_mat.set_albedo(tint);
                v.body_mat.set_emission(tint);
                let head = col(0.86,0.96,1.0).lerp(Color::WHITE,flash);
                v.head_mat.set_albedo(head);
                v.head_mat.set_emission(head);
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
        // Soft-lit spectral body + large pale head with a low emission floor,
        // so silhouettes stay readable against every map without any glow pass.
        let body_albedo = col(r * 0.62, g * 0.62, b * 0.62);
        let mut body_mat = std_mat(body_albedo, 0.48, 0.22);
        enable_emission(&mut body_mat, body_albedo, 0.24);
        let mut head_mat = std_mat(col(0.90, 0.93, 0.97), 0.38, 0.15);
        enable_emission(&mut head_mat, col(0.90, 0.93, 0.97), 0.16);
        let mut ring_mat = std_mat(col(r * 0.42, g * 0.42, b * 0.42), 0.55, 0.30);
        enable_emission(&mut ring_mat, col(r * 0.80, g * 0.80, b * 0.80), 0.55);
        // Body capsule (feet at y=0, top at BODY_HEIGHT).
        let body = add_mesh(&mut root, &self.unit_capsule, &body_mat, Vector3::new(0.0, BODY_HEIGHT * 0.5, 0.0), Vector3::new(1.0, 1.0, 1.0));
        // Large head sphere sitting on the shoulders.
        let head = add_mesh(
            &mut root,
            &self.unit_sphere,
            &head_mat,
            Vector3::new(0.0, HEAD_CENTER_Y, 0.0),
            Vector3::new(HEAD_RADIUS, HEAD_RADIUS, HEAD_RADIUS),
        );
        let _ = add_mesh(&mut root, &self.torus_pad, &ring_mat, Vector3::new(0.0, 0.05, 0.0), Vector3::new(0.9, 0.55, 0.9));
        self.player_vis.insert(
            id,
            PlayerVis { root, body, head, body_mat, head_mat, body_albedo, flash_on: false },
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
            // Crouch: squash the body capsule from the feet and lower the head.
            let ck = p.crouch_amt.clamp(0.0, 1.0);
            let body_h = BODY_HEIGHT + (CROUCH_BODY_HEIGHT - BODY_HEIGHT) * ck;
            v.body.set_scale(Vector3::new(1.0, body_h / BODY_HEIGHT, 1.0));
            v.body.set_position(Vector3::new(0.0, body_h * 0.5, 0.0));
            v.head.set_position(Vector3::new(
                0.0,
                HEAD_CENTER_Y + (CROUCH_HEAD_CENTER_Y - HEAD_CENTER_Y) * ck,
                0.0,
            ));
            v.root.set_visible(true);
            let base_albedo = if invuln {
                base_albedo.lerp(col(0.5,0.95,1.0),0.50+0.25*(t*14.0).sin() as f64)
            } else { base_albedo };
            if v.flash_on == flash && v.body_albedo == base_albedo { continue; }
            v.body_albedo = base_albedo;
            v.flash_on = flash;
            if flash {
                v.body_mat.set_albedo(col(0.98, 0.98, 0.98));
                v.body_mat.set_emission(col(0.98, 0.98, 0.98));
            } else {
                v.body_mat.set_albedo(base_albedo);
                v.body_mat.set_emission(base_albedo);
            }
            let head_col = if flash { col(1.0, 1.0, 1.0) } else { col(0.90, 0.93, 0.97) };
            v.head_mat.set_albedo(head_col);
            v.head_mat.set_emission(head_col);
        }
        self.player_vis.retain(|id,v| {
            let keep = *id != my_id && players.contains_key(id);
            if !keep { v.root.queue_free(); }
            keep
        });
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
        for _ in 0..count.min(128usize.saturating_sub(self.fx.len())) {
            let dx = next(&mut seed);
            let dy = next(&mut seed) * 0.8 + 0.35;
            let dz = next(&mut seed);
            let l = (dx * dx + dy * dy + dz * dz).sqrt().max(0.001);
            let sp = speed * (0.45 + 0.55 * (next(&mut seed).abs()));
            let vel = Vector3::new(dx / l * sp, dy / l * sp, dz / l * sp);
            let mut node = self.fx_pool.pop().unwrap_or_else(|| {
                let mut node = MeshInstance3D::new_alloc();
                node.set_mesh(Some(&self.unit_box));
                node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                self.fx_root.add_child(&node);
                node
            });
            node.set_visible(true);
            node.set_material_override(Some(&mat));
            node.set_position(pos);
            let s = 0.045 + 0.055 * next(&mut seed).abs();
            let base = Vector3::new(s*0.68, s*1.53, s*0.68);
            node.set_scale(base);
            node.set_rotation(Vector3::new(next(&mut seed) * 3.0, next(&mut seed) * 3.0, next(&mut seed) * 3.0));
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
                let mut node = self.fx.swap_remove(i).node;
                node.set_visible(false);
                self.fx_pool.push(node);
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
