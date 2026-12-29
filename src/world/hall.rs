use super::*;
use crate::drills::{self as d,Run,Style};
use godot::classes::Label3D;

struct Target {
    body:Gd<MeshInstance3D>,ring:Gd<MeshInstance3D>,mark:Gd<Node3D>,
}

pub struct Scene {
    root:Gd<Node3D>, previous:Option<Gd<Environment>>,
    targets:Vec<Target>,core:Gd<MeshInstance3D>,effects:Vec<Gd<MeshInstance3D>>,
    sphere:Gd<Mesh>,cube:Gd<Mesh>,materials:Vec<Gd<StandardMaterial3D>>,
    trim:Gd<StandardMaterial3D>,
}

pub fn tint(st:Style)->Color {
    let (r,g,b)=d::COLORS[if st.color==0{st.theme}else{st.color}];
    col(r,g,b)
}

fn sign(root:&mut Gd<Node3D>,text:&str,pos:Vector3,color:Color,size:i32){
    let mut label=Label3D::new_alloc();
    label.set_text(text);
    label.set_font_size(size);
    label.set_pixel_size(0.012);
    label.set_modulate(color);
    label.set_position(pos);
    root.add_child(&label);
}

impl Scene {
    pub fn new(world:&mut World,run:&Run)->Self{
        if let Some(r)=&mut world.static_root{r.set_visible(false);}
        world.clear_dynamic();
        world.sun.set_visible(false);world.fill.set_visible(false);
        world.rim.set_visible(false);world.orb_light.set_visible(false);
        let previous=world.world_env.get_environment();
        let st=run.key.style;
        let target=tint(st);
        let (floor,wall,trim)=match st.theme {
            0=>(col(0.42,0.46,0.51),col(0.68,0.73,0.78),col(0.1,0.3,0.6)),
            1=>(col(0.035,0.06,0.095),col(0.055,0.09,0.15),col(0.12,0.83,1.)),
            2=>(col(0.045,0.035,0.08),col(0.06,0.05,0.12),col(0.66,0.39,1.)),
            3=>(col(0.06,0.025,0.08),col(0.12,0.035,0.14),col(1.,0.24,0.65)),
            4=>(col(0.025,0.03,0.045),col(0.045,0.055,0.075),col(0.42,0.57,0.74)),
            _=>(col(0.12,0.22,0.25),col(0.15,0.30,0.36),col(0.96,0.72,0.21)),
        };
        let mut env=Environment::new_gd();
        env.set_background(BgMode::COLOR);
        env.set_bg_color(wall);
        env.set_ambient_source(AmbientSource::COLOR);
        env.set_ambient_light_color(col(0.8,0.87,1.));
        env.set_ambient_light_energy(0.55*st.light as f32/100.);
        env.set_tonemapper(ToneMapper::LINEAR);
        world.world_env.set_environment(&env);
        let mut root=Node3D::new_alloc();
        root.set_name("AimHall3D");
        world.root.add_child(&root);
        for (rotation,energy,color) in [
            (Vector3::new(-0.7,-0.5,0.),0.95,col(0.9,0.94,1.)),
            (Vector3::new(-0.4,2.4,0.),0.35,col(0.55,0.72,1.))] {
            let mut light=DirectionalLight3D::new_alloc();
            light.set_rotation(rotation);
            light.set_color(color);
            light.set_param(LightParam::ENERGY,energy*st.light as f32/100.);
            light.set_shadow(false);
            root.add_child(&light);
        }
        let cube=unit_box(Vector3::ONE);
        let sphere=sphere_mesh(1.,28,16);
        let mut floor_mat=std_mat(floor,0.86,0.04);
        if let Some(tex)=grid_texture(floor,floor.lerp(trim,0.12),floor.lerp(trim,0.27)){
            floor_mat.set_texture(TextureParam::ALBEDO,&tex);
            floor_mat.set_albedo(Color::WHITE);
            floor_mat.set_uv1_scale(Vector3::new(12.,1.,12.));
            floor_mat.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
            floor_mat.set_flag(godot::classes::base_material_3d::Flags::UV1_USE_TRIPLANAR,true);
        }
        let wall_mat=std_mat(wall,0.95,0.0);
        let pillar_mat=std_mat(wall.lerp(floor,0.6),0.7,0.15);
        let mut trim_mat=std_mat(trim*0.55,0.65,0.);
        enable_emission(&mut trim_mat,trim,0.38);
        add_mesh(&mut root,&cube,&floor_mat,Vector3::new(0.,-0.18,1.),Vector3::new(46.,0.36,50.));
        for o in &run.map.solids {
            add_mesh(&mut root,&cube,if o.style==0{&wall_mat}else{&pillar_mat},
                Vector3::new(o.cx,o.h*0.5,o.cz),Vector3::new(o.hx*2.,o.h,o.hz*2.));
        }
        // Architectural frame and distance markers give clean perspective cues.
        for z in [-22.,-14.,-6.,2.,10.,18.,25.] {
            for side in [-1.,1.] {
                add_mesh(&mut root,&cube,&trim_mat,Vector3::new(side*22.4,4.,z),Vector3::new(0.07,8.,0.1));
            }
            add_mesh(&mut root,&cube,&trim_mat,Vector3::new(0.,0.012,z),Vector3::new(44.,0.02,0.045));
        }
        for x in [-16.,-8.,0.,8.,16.] {
            add_mesh(&mut root,&cube,&trim_mat,Vector3::new(x,0.013,1.),Vector3::new(0.045,0.02,48.));
        }
        for y in [0.2,15.,18.5] {
            add_mesh(&mut root,&cube,&trim_mat,Vector3::new(0.,y,-23.45),Vector3::new(45.,0.07,0.05));
        }
        match run.key.spec.arena(){
            2=>{
                for z in [-18.,-8.,2.] {
                    add_mesh(&mut root,&cube,&pillar_mat,Vector3::new(0.,18.,z),Vector3::new(46.,0.3,0.6));
                    add_mesh(&mut root,&cube,&trim_mat,Vector3::new(0.,17.82,z+0.1),Vector3::new(42.,0.03,0.08));
                }
            }
            3=>{
                let torus=torus_mesh(17.8,18.,96,8);
                add_mesh(&mut root,&torus,&trim_mat,Vector3::new(0.,0.035,1.),Vector3::new(1.,0.1,1.));
                add_mesh(&mut root,&torus,&pillar_mat,Vector3::new(0.,17.,1.),Vector3::new(1.,2.,1.));
            }
            _=>{
                for x in [-18.,18.] {
                    add_mesh(&mut root,&cube,&pillar_mat,Vector3::new(x,18.,0.),Vector3::new(0.4,0.4,49.));
                }
            }
        }
        if st.theme==2 {
            for i in 0..80 {
                add_mesh(&mut root,&cube,&trim_mat,
                    Vector3::new((i*137%440) as f32/10.-22.,3.+(i*67%150) as f32/10.,-23.4),
                    Vector3::splat(0.045+(i%3) as f32*0.02));
            }
        }
        if run.mode==d::ORBIT {
            let boundary=torus_mesh(4.96,5.04,96,8);
            add_mesh(&mut root,&boundary,&trim_mat,Vector3::new(0.,0.035,1.),Vector3::new(1.,0.1,1.));
        }
        batch_boxes(&mut root,&cube);
        sign(&mut root,&format!("ORB / {}",d::ROOMS[run.key.spec.arena()].to_uppercase()),
            Vector3::new(0.,16.8,-23.4),trim,100);
        sign(&mut root,"ORB ARENA   /   01 — 20",Vector3::new(0.,15.6,-23.4),trim,42);
        for (i,z) in [(0,2.),(1,-6.),(2,-14.)]{
            sign(&mut root,&format!("{} M",18+i*8),Vector3::new(-21.,1.6,z),trim,38);
        }
        let mut materials=vec![std_mat(target,0.48,0.0),std_mat(col(1.,0.09,0.14),0.6,0.),
            std_mat(target.lerp(wall,0.7),0.7,0.),std_mat(col(0.25,0.19,0.4),0.55,0.2)];
        for &(r,g,b) in &d::COLORS[1..] {materials.push(std_mat(col(r,g,b),0.55,0.));}
        for m in &mut materials {
            let c=m.get_albedo();
            enable_emission(m,c,0.20);
        }
        let ring_mesh=torus_mesh(1.09,1.15,40,8);
        let mut targets=Vec::with_capacity(64);
        let white=unshaded_mat(Color::WHITE);
        for i in 0..64 {
            let mut body=add_mesh(&mut root,&sphere,&materials[0],Vector3::ZERO,Vector3::ONE);
            body.set_name(&format!("Target{i:02}"));
            body.set_visible(false);
            let mut ring=add_mesh_rot(&mut root,&ring_mesh,&white,Vector3::ZERO,Vector3::ONE,Vector3::new(std::f32::consts::FRAC_PI_2,0.,0.));
            ring.set_visible(false);
            let mut mark=Node3D::new_alloc();
            for angle in [-0.7854,0.7854] {
                add_mesh_rot(&mut mark,&cube,&white,Vector3::new(0.,0.,1.01),
                    Vector3::new(1.2,0.14,0.04),Vector3::new(0.,0.,angle));
            }
            mark.set_visible(false);
            root.add_child(&mark);
            targets.push(Target{body,ring,mark});
        }
        let mut core=add_mesh(&mut root,&sphere,&materials[0],Vector3::ZERO,Vector3::ONE);
        core.set_name("BossCore");core.set_visible(false);
        let mut effects=Vec::with_capacity(96);
        for _ in 0..96 {
            let mut fx=add_mesh(&mut root,&sphere,&trim_mat,Vector3::ZERO,Vector3::splat(0.035));
            fx.set_visible(false);effects.push(fx);
        }
        Self{root,previous,targets,core,effects,sphere,cube,materials,trim:trim_mat}
    }

    pub fn sync(&mut self,world:&mut World,r:&Run,fov:f32){
        let (yaw,pitch)=r.weapon.kick.view(r.yaw,r.pitch);
        world.camera_fps(r.player.eye(),yaw,pitch,fov);
        for (i,t) in self.targets.iter_mut().enumerate(){
            let ball=r.balls.get(i).filter(|b|r.pre<=0.&&b.visible());
            t.body.set_visible(ball.is_some());t.ring.set_visible(false);t.mark.set_visible(false);
            let Some(b)=ball else{continue};
            let p=r.center(b);let radius=r.radius(b);
            let material=if b.trap{1}else{match r.mode {
                d::BOSS=>3,d::SWITCH if i!=r.active=>2,
                d::DISCO=>4+i%5,d::TRAITOR if i==r.traitor=>5,_=>0}};
            t.body.set_mesh(Some(if b.trap{&self.cube}else{&self.sphere}));
            t.body.set_material_override(Some(&self.materials[material]));
            t.body.set_position(p);
            t.body.set_scale(Vector3::splat(radius*if b.trap{2.}else{1.}));
            if b.trap {t.mark.set_visible(true);t.mark.set_position(p);t.mark.set_scale(Vector3::splat(radius));}
            if r.mode==d::SWITCH&&i==r.active||r.mode==d::TRAITOR&&i==r.traitor {
                t.ring.set_visible(true);t.ring.set_position(p);t.ring.set_scale(Vector3::splat(radius));
            }
        }
        self.core.set_visible(false);
        if r.mode==d::BOSS&&r.pre<=0.{
            let (p,radius,open)=r.boss_core();
            self.core.set_visible(open);self.core.set_position(p);self.core.set_scale(Vector3::splat(radius));
        }
        let mut n=0;
        if r.key.style.fx!=0 {
            for spark in r.sparks.iter().filter(|s|s.good) {
                let count=if r.key.style.fx==1 {4}else{8};
                for j in 0..count {
                    if n>=self.effects.len(){break;}
                    let a=j as f32*std::f32::consts::TAU/count as f32;
                    let fx=&mut self.effects[n];n+=1;
                    fx.set_visible(true);
                    fx.set_position(spark.p+Vector3::new(a.sin(),a.cos(),0.2)*spark.age*1.6);
                    fx.set_scale(Vector3::splat((0.06-spark.age*0.14).max(0.01)));
                }
            }
        }
        for fx in self.effects.iter_mut().skip(n){fx.set_visible(false);}
        if r.mode==d::DISCO&&r.key.style.pulse{
            self.trim.set_emission_energy_multiplier(0.38+0.10*(r.time*6.28).sin());
        }
    }

    pub fn close(mut self,world:&mut World){
        self.root.set_visible(false);
        self.root.queue_free();
        if let Some(env)=self.previous {world.world_env.set_environment(&env);}
        if let Some(root)=&mut world.static_root {root.set_visible(true);}
        world.sun.set_visible(true);world.fill.set_visible(true);
        world.rim.set_visible(true);world.orb_light.set_visible(true);
    }
}
