use super::*;
use crate::drills::{self as d, Run, Spec, Score, Style};

impl App {
    pub fn drill_key(&self, spec:Spec)->d::Key {
        let p=&self.profile;
        let duel=spec.kind==d::DUEL;
        d::Key{revision:3,spec:if duel {Spec::preset(d::DUEL,1)}else{spec},
            weapon:if duel{Default::default()}else{p.weapon},
            style:if duel{Style::default()}else{p.hall.style},
            fov:if duel{90.}else{p.fov},cm:p.cm360,dpi:p.dpi,cross_scale:if duel{1.}else{p.crosshair_scale}}
    }

    fn persist_hall(&mut self){
        if !save::save_profile(&self.profile){self.set_toast("Не удалось сохранить профиль",1);}
    }

    pub(super) fn hall_action(&mut self, cmd:Cmd){
        self.zones.clear();
        let book=&mut self.profile.hall;
        match cmd {
            Cmd::Open=>{
                self.hall.category=d::category(book.selected.kind);
                self.hall.page=0;
                self.goto(Screen::Hall);
            }
            Cmd::Category(n)=>{
                self.hall.category=n;
                if n!=3 && d::category(book.selected.kind)!=n {
                    book.selected=Spec::preset(d::catalog(n)[0],book.selected.level);
                }
                self.hall.page=0;
            }
            Cmd::Pick(i)=>{
                if book.selected.kind!=i {book.selected=Spec::preset(i,book.selected.level);}
                self.hall.page=0;
            }
            Cmd::Page(i)=>self.hall.page=i,
            Cmd::Edit(i,step)=>{
                let boost=if Input::singleton().is_physical_key_pressed(Key::SHIFT){10}else{1};
                book.selected.adjust(i,if i==8{step}else{step*boost});
            }
            Cmd::Theme(i)=>{book.style.theme=i;book.style.color=0;}
            Cmd::Style(i)=>{
                let s=&mut book.style;
                match i {
                    0=>s.color=(s.color+1)%6,1=>s.sight=(s.sight+1)%4,
                    2=>s.light=if s.light>=140{40}else{s.light+10},
                    3=>s.fx=(s.fx+1)%3,4=>s.sound=(s.sound+1)%4,
                    5=>s.pulse=!s.pulse,6=>s.music=!s.music,_=>{}
                }
                if i==4 && s.sound>0 {self.audio.play("hit",-6.,[1.,0.85,1.3,1.8][s.sound]);}
            }
            Cmd::Save=>{
                let slot=(book.selected,book.style,self.profile.weapon);
                if book.slots.contains(&slot){self.set_toast("Этот пресет уже сохранён",0);return;}
                if book.slots.len()==9{self.set_toast("Все 9 слотов заняты. Удалите ненужный пресет.",1);return;}
                book.slots.push(slot);
                self.set_toast("Пресет сохранён в «Пользовательские»",2);
                self.persist_hall();
            }
            Cmd::Load(i)=>{
                let Some(&(spec,style,weapon))=book.slots.get(i) else{return};
                book.selected=spec;book.style=style;self.profile.weapon=weapon;
                self.hall.page=0;
            }
            Cmd::Delete(i)=>{
                if i<book.slots.len(){book.slots.remove(i);self.persist_hall();}
            }
            Cmd::Start|Cmd::Again=>{
                if self.in_online{return;}
                if book.selected.kind==d::DUEL {
                    self.hall.duel_host=true;
                    self.persist_hall();
                    self.create_lobby();
                }else {
                    self.persist_hall();
                    self.start_drill(now_seed(),false);
                }
                return;
            }
            Cmd::Pause=>{
                let Some(r)=self.hall.run.as_mut() else{return};
                r.paused=!r.paused;
                if r.paused {self.release_mouse();}else{self.capture_mouse();}
                return;
            }
            Cmd::Finish=>{
                if !self.in_online { self.end_drill(); }
                return;
            }
            Cmd::Back=>{
                if self.in_online { self.leave_to_main(None); }
                else if self.screen==Screen::Hall {
                    self.persist_hall(); self.goto(Screen::Main);
                }else{
                    self.cleanup_match();self.goto(Screen::Hall);
                }
            }
            Cmd::Host=>{self.hall.duel_host=false;self.goto(Screen::JoinSetup);}
        }
        self.audio.play("click",-12.,1.05);
    }

    pub(super) fn hall_key(&mut self,key:Key){
        if self.screen==Screen::Hall && self.hall.page==2 && self.profile.hall.selected.kind!=d::DUEL{
            let preset=self.profile.weapon.preset;
            let edit=match key{
                Key::TAB=>Some(WeaponControl::Tab(!self.recoil_tab)),
                Key::SPACE=>Some(WeaponControl::Switch),
                Key::LEFT=>Some(WeaponControl::Adjust(-5)),
                Key::RIGHT=>Some(WeaponControl::Adjust(5)),
                Key::UP=>Some(WeaponControl::Choose((preset+3)%4)),
                Key::DOWN=>Some(WeaponControl::Choose((preset+1)%4)),
                Key::R=>Some(WeaponControl::Reset),_=>None,
            };
            if let Some(action)=edit{self.handle_action(UiAction::Weapon(action));return;}
        }
        let cmd=match (self.screen,key) {
            (Screen::Drill,Key::ESCAPE)=>Cmd::Pause,
            (_,Key::ESCAPE)=>Cmd::Back,
            (Screen::Hall,Key::ENTER|Key::KP_ENTER)=>Cmd::Start,
            (Screen::Report,Key::ENTER|Key::KP_ENTER) if !self.in_online=>Cmd::Again,
            (Screen::Hall,Key::TAB)=>Cmd::Category((self.hall.category+1)%4),
            (Screen::Hall,Key::UP|Key::DOWN) if self.hall.category!=3=>{
                let list=d::catalog(self.hall.category);
                let i=list.iter().position(|&k|k==self.profile.hall.selected.kind).unwrap_or(0);
                Cmd::Pick(list[(i+if key==Key::DOWN{1}else{list.len()-1})%list.len()])
            }
            _=>return
        };
        self.hall_action(cmd);
    }

    pub(super) fn start_drill(&mut self,seed:u64,duel:bool){
        if let Some(scene)=self.hall.scene.take(){scene.close(&mut self.world);}
        let spec=if duel{Spec::preset(d::DUEL,1)}else{self.profile.hall.selected};
        let run=Run::new(self.drill_key(spec),seed);
        let mut scene=crate::world::hall::Scene::new(&mut self.world,&run);
        scene.sync(&mut self.world,&run,run.key.fov);
        self.hall.scene=Some(scene);
        self.hall.run=Some(run);
        self.hall.remote=None;self.hall.aborted=false;
        self.hall.pb=false;self.hall.earned=0;
        self.countdown=None;
        self.world.root.set_visible(true);
        self.jump_down=false;
        self.screen=Screen::Drill;
        self.focus=None;
        self.toast=None;
        self.capture_mouse();
    }

    pub(super) fn accept_duel_score(&mut self,score:Score){
        if self.hall.duel_host && matches!(self.screen,Screen::Drill|Screen::Report)
            && self.hall.remote.is_none() && score.valid_duel(){self.hall.remote=Some(score);}
    }

    pub(super) fn update_drill(&mut self,dt:f32){
        let Some(r)=self.hall.run.as_mut() else{return};
        let paused=r.paused;
        if paused && !self.in_online{return;}
        let inp=Input::singleton();
        let crouch=inp.is_physical_key_pressed(Key::CTRL)||inp.is_physical_key_pressed(Key::C);
        if !paused&&r.pre<=0.&&r.key.spec.kind!=d::DUEL {
            let forward=Vector3::new(-r.yaw.sin(),0.,-r.yaw.cos());
            let right=Vector3::new(r.yaw.cos(),0.,-r.yaw.sin());
            let mut wish=Vector3::ZERO;
            for (key,axis) in [(Key::W,forward),(Key::S,-forward),(Key::D,right),(Key::A,-right)]{
                if inp.is_physical_key_pressed(key){wish+=axis;}
            }
            let jump=inp.is_physical_key_pressed(Key::SPACE);
            r.player.step_move(&r.map,if wish.length_squared()>0. {wish.normalized()}else{wish},
                jump&&!self.jump_down,crouch,dt.min(0.05));
            if r.mode==d::ORBIT {r.constrain_orbit();}
            self.jump_down=jump;
        }
        let beat=r.beat;
        let before=r.pre;
        let style=r.key.style;
        // Online menus cannot stop a duel clock.
        if self.in_online {r.paused=false;}
        r.tick(dt.max(0.),self.fire_held&&!paused,self.fire_tap&&!paused,crouch);
        r.paused=paused;
        if let Some(scene)=self.hall.scene.as_mut(){scene.sync(&mut self.world,r,self.aim.fov(r.key.fov));}
        self.fire_tap=false;
        if style.sound!=0 {
            if before>0. && r.pre<=0. {self.audio.play("go",-6.,1.);}
            if r.last_hit!=0 {
                self.audio.play(if r.last_hit>0{"hit"}else{"deny"},-6.,[1.,0.85,1.3,1.8][style.sound]);
            }
        }
        if r.beat!=beat && style.music {
            // Original syncopated bass and percussion from the game's synth voices.
            let step=r.beat as usize%16;
            if step%4==0 {self.audio.play("shoot",-15.,0.68);}
            if step%4==2 {self.audio.play("click",-12.,1.7);}
            let semi=[0,-1,7,10,-1,3,-1,12,5,-1,3,7,-1,10,5,-1][step];
            if semi>=0 {self.audio.play("beep",-12.,0.69*2f32.powf(semi as f32/12.));}
        }
        if r.over {self.end_drill();}
    }

    fn end_drill(&mut self){
        let Some(run)=self.hall.run.as_mut() else{return};
        let score=run.score.clone();
        let key=run.key.clone();
        let finished=run.over||key.spec.seconds==0;
        run.over=true;
        self.release_mouse();
        self.screen=Screen::Report;
        if self.in_online {
            if let Some(h)=&self.host {h.broadcast(&S2C::DuelDone{score:score.clone()});}
            if let Some(c)=&self.client {c.send(&C2S::DuelDone{score:score.clone()});}
        }
        if finished && score.elapsed_ms>0 && (score.hits+score.misses>0||self.in_online){
            (self.hall.pb,self.hall.earned)=self.profile.hall.record(key,score);
            self.persist_hall();
        }
    }
}
