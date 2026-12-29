//! Three training ranges. Trajectories are parameterized in local lane units;
//! movement, occlusion, shots, targets and impact effects all use world metres.
use crate::{sim::Rng, weapon::{Settings, Weapon}};
use crate::map::{MapDef,MapId,Obstacle,ray_sphere};
use crate::sim::PlayerState;
use godot::builtin::{Vector2 as V,Vector3 as P};
use serde::{Deserialize, Serialize};

pub const CATEGORIES: [&str;4] = ["ТРЕНИРОВКА","АРКАДА","ИСПЫТАНИЯ","ПОЛЬЗОВАТЕЛЬСКИЕ"];
pub const LEVELS: [&str;4] = ["Лёгкая","Обычная","Сложная","Эксперт"];
pub const PATHS: [&str;6] = ["Случайная","Дрейф","Плавная","Быстрая","Хаос","Рывки"];
pub const THEMES: [&str;6] = ["Минимализм","Неон","Космос","Ретро","Ночь","Чудаки"];
pub const ROOMS:[&str;4]=["Авто","Вектор","Каскад","Орбита"];
pub const COLORS:[(f32,f32,f32);6]=[(0.10,0.27,0.54),(0.14,0.95,1.),(1.,0.74,0.27),(1.,0.35,0.81),(0.8,0.94,1.),(0.65,1.,0.29)];
pub const TRACK: usize=0;
pub const CLICK: usize=1;
pub const SWITCH: usize=2;
pub const POP: usize=3;
pub const FLICK: usize=4;
pub const MICRO: usize=5;
pub const REACT: usize=6;
pub const PRECISION: usize=7;
pub const MIX: usize=8;
pub const APOC: usize=9;
pub const RED: usize=10;
pub const BOSS: usize=11;
pub const TRAITOR: usize=12;
pub const CHAOS: usize=13;
pub const COMBO: usize=14;
pub const DISCO: usize=15;
pub const MAD: usize=16;
pub const SPEED: usize=17;
pub const DUEL: usize=18;
// Persisted scenario IDs are append-only, independent of menu position.
pub const ORBIT: usize=19;
pub const ORBIT_PATHS:[&str;6]=["Случайная","Дрейф","Плавная","Виражи","Ускорения","Реверсы"];
pub const MODES: [(&str,&str);20] = [
    ("Tracking","Ведите цель при резких поворотах, подъёмах и спусках."),
    ("Clicking","Один клик на шар. Меняйте размер и движение."),
    ("Target Switching","Переносите огонь между ближними и дальними целями."),
    ("Popcorn","Ловите прыгающие шары на взлёте или падении."),
    ("Flick","Успейте попасть до исчезновения мишени."),
    ("Micro Flick","Микроцели рядом с центром. Минимум движения."),
    ("Reaction","Дождитесь сигнала. Фальстарт отнимает очки."),
    ("Precision","С каждым попаданием мишени становятся меньше."),
    ("Mixed","Каждые 8 секунд меняется техника стрельбы."),
    ("Попкорновый апокалипсис","Каждые 8 попаданий — новая волна прыжков."),
    ("Не трогай красное","Бейте круги. Красные квадраты с крестом — ловушки."),
    ("Босс-шар","Три фазы. Снимите броню, попадая в открытое ядро."),
    ("Мишень-предатель","Один шар срывается с места. Поймайте его за бонус."),
    ("Шаровой хаос","У каждого шара свои скорость, размер и гравитация."),
    ("Комбо-мания","Серия даёт до ×8 очков. Промах обнуляет множитель."),
    ("Диско","Сбейте танцующие шары под ритм синтезатора."),
    ("Бесконечное безумие","Темп растёт без конца. Завершение через Esc."),
    ("Speed Challenge","Сбейте заданное число шаров. Побеждает лучшее время."),
    ("Дуэль реакций","Два игрока · 10 сигналов. Хост здесь, гость через «Подключиться»."),
    ("Трекинг 360°","Ведите шар вокруг себя. +10 за попадание, затем по +15 в зажиме."),
];

pub fn category(kind:usize)->usize { if kind<9||kind==ORBIT {0} else if kind<17 {1} else {2} }
pub fn catalog(cat:usize)->&'static [usize] {
    match cat {
        0=>&[TRACK,ORBIT,CLICK,SWITCH,POP,FLICK,MICRO,REACT,PRECISION,MIX],
        1=>&[APOC,RED,BOSS,TRAITOR,CHAOS,COMBO,DISCO,MAD],
        2=>&[SPEED,DUEL], _=>&[],
    }
}

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct Spec {
    pub room:usize,
    pub kind:usize, pub level:usize, pub size:i32, pub count:i32, pub speed:i32,
    pub path:usize, pub interval:i32, pub seconds:i32, pub goal:i32,
}
impl Default for Spec {
    fn default()->Self { Self{room:0,kind:TRACK,level:1,size:100,count:1,speed:100,path:0,interval:250,seconds:60,goal:60} }
}
impl Spec {
    pub fn arena(self)->usize{
        if self.room!=0 {return self.room;}
        match self.kind {
            POP|APOC|SWITCH|CHAOS|TRAITOR|MAD=>2,
            BOSS|COMBO|DISCO|RED|SPEED|ORBIT=>3,
            _=>1,
        }
    }
    pub fn preset(kind:usize,level:usize)->Self {
        let l=level.min(3);
        let mut s=Self {kind,level:l,size:[135,100,80,60][l],speed:[65,100,135,175][l],
            count:match kind {TRACK|FLICK|REACT|MICRO|BOSS|DUEL=>1,RED|CHAOS|APOC|DISCO=>10,_=>5},
            interval:if matches!(kind,REACT|DUEL){650}else{[350,250,180,120][l]},
            seconds:match kind {SPEED=>30,MAD=>0,DUEL=>25,_=>60},..Self::default()};
        s.sanitize(); s
    }
    pub fn sanitize(&mut self){
        self.room=self.room.min(3);
        self.kind=self.kind.min(MODES.len()-1); self.level=self.level.min(3); self.path=self.path.min(PATHS.len()-1);
        self.size=self.size.clamp(20,250); self.speed=self.speed.clamp(5,400);
        self.count=self.count.clamp(if matches!(self.kind,RED|SWITCH|TRAITOR){2}else{1},64);
        self.interval=self.interval.clamp(0,4000); self.seconds=self.seconds.clamp(0,1800);
        self.goal=self.goal.clamp(1,999);
        if self.kind==MAD {self.seconds=0;}
        if self.kind==BOSS {self.count=1;}
        if self.kind==ORBIT {self.count=1;self.interval=0;}
    }
    pub fn adjust(&mut self,row:usize,d:i32){
        match row {
            0=>*self=Self{room:self.room,..Self::preset(self.kind,(self.level as i32+d.signum()).rem_euclid(4) as usize)},
            1=>self.size+=5*d,2=>self.count+=d,3=>self.speed+=5*d,
            4=>self.path=(self.path as i32+d.signum()).rem_euclid(PATHS.len() as i32) as usize,
            5=>self.interval+=25*d,6=>self.seconds+=d,7=>self.goal+=d,8=>self.seconds=d,
            9=>self.room=(self.room+1)%ROOMS.len(),_=>{}
        }
        self.sanitize();
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct Style {
    pub theme:usize, pub color:usize, pub sight:usize, pub light:i32, pub fx:usize,
    pub sound:usize, pub pulse:bool, pub music:bool,
}
impl Default for Style {
    fn default()->Self { Self{theme:1,color:0,sight:0,light:100,fx:1,sound:1,pulse:false,music:false} }
}
impl Style {
    pub fn sanitize(&mut self) {
        self.theme=self.theme.min(5); self.color=self.color.min(5); self.sight=self.sight.min(3);
        self.light=self.light.clamp(40,140); self.fx=self.fx.min(2);self.sound=self.sound.min(3);
    }
}

#[derive(Default,Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
pub struct Score {
    pub points:i32, pub hits:u32, pub misses:u32, pub best_chain:u32, pub elapsed_ms:u32,
    pub reaction_ms:u32, pub cleared:bool,
}
impl Score {
    pub fn accuracy(&self)->f32 {100.0*self.hits as f32/(self.hits+self.misses).max(1) as f32}
    pub fn valid_duel(&self)->bool {
        self.points>=0 && self.points<=10000 && self.hits<=10 && self.misses<=300 && self.reaction_ms<=2500
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
pub struct Key {
    #[serde(default)]
    pub revision:u8,
    pub spec:Spec, pub weapon:Settings, pub style:Style, pub fov:f32, pub cm:f32, pub dpi:f32,
    #[serde(default="default_scale")]
    pub cross_scale:f32,
}
fn default_scale()->f32{1.}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct History { pub key:Key, pub best:Score, pub recent:Vec<Score> }
#[derive(Default,Clone,Debug,Serialize,Deserialize)]
#[serde(default)]
pub struct Library {
    pub selected:Spec, pub style:Style, pub slots:Vec<(Spec,Style,Settings)>,
    pub history:Vec<History>, pub badges:u32,
}
pub const BADGES:[&str;6]=["Первый хлопок","Хирург • 20 без промаха","Молния • до 250 мс","Завтрак босса","Спринтер","Попкорн XXL"];
impl Library {
    pub fn sanitize(&mut self){
        self.selected.sanitize();self.style.sanitize();
        self.slots.truncate(9);
        for (s,t,w) in &mut self.slots {s.sanitize();t.sanitize();w.sanitize();}
        self.badges&=63;
        self.history.truncate(512);
        for h in &mut self.history {h.recent.truncate(10);}
    }
    pub fn find(&self,key:&Key)->Option<&History>{self.history.iter().find(|h|h.key==*key)}
    pub fn record(&mut self,key:Key,score:Score)->(bool,u32){
        let kind=key.spec.kind;
        let old=self.badges;
        for (i,ok) in [score.hits>0,score.best_chain>=20,score.reaction_ms>0&&score.reaction_ms<=250&&score.hits>=5,
            kind==BOSS&&score.cleared,kind==SPEED&&score.cleared,kind==APOC&&score.hits>=32].into_iter().enumerate(){
            if ok {self.badges |= 1<<i;}
        }
        let mut h=match self.history.iter().position(|h|h.key==key){
            Some(i)=>self.history.remove(i),None=>History{key,best:Score::default(),recent:Vec::new()}
        };
        let pb=if kind==SPEED {score.cleared && (!h.best.cleared||score.elapsed_ms<h.best.elapsed_ms)}
            else if kind==BOSS {score.cleared && (!h.best.cleared||score.elapsed_ms<h.best.elapsed_ms) || !score.cleared && score.points>h.best.points}
            else {score.points>h.best.points};
        if pb {h.best=score.clone();}
        h.recent.push(score);
        if h.recent.len()>10 {h.recent.remove(0);}
        self.history.insert(0,h);self.history.truncate(512);
        (pb,self.badges^old)
    }
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Cmd {
    Open,Category(usize),Pick(usize),Start,Edit(usize,i32),Save,Load(usize),Delete(usize),
    Theme(usize),Style(usize),Page(usize),Pause,Finish,Again,Back,Host,
}
#[derive(Default)]
pub struct Hall {
    pub scene:Option<crate::world::hall::Scene>,
    pub category:usize,pub page:usize,pub run:Option<Run>,pub pb:bool,pub earned:u32,
    pub duel_host:bool,pub remote:Option<Score>,pub aborted:bool,
}

#[derive(Clone,Copy,Default)]
pub struct Ball {
    pub p:V, pub r:f32, pub age:f32, pub wait:f32, pub hp:i32, pub trap:bool,
    vel:V, home:V, desired:V, gravity:f32, path:usize, base:f32, turn:f32, depth:f32,
    drift:f32, depth_goal:f32, rise_turn:f32, depth_turn:f32,
}
impl Ball {
    pub fn visible(self)->bool { self.wait<=0.0 }
    // Sample decisions on a per-target clock, never once per rendered frame.
    fn steer(&mut self, rng:&mut Rng, path:usize, step:f32){
        let (lo,hi,pace,response)=match path {
            1=>(0.36,0.82,79.,6.),2=>(0.32,0.73,206.,7.),
            3=>(0.21,0.56,370.,12.),4=>(0.14,0.41,325.,16.),
            5=>(0.13,0.34,410.,27.),_=>(0.23,0.57,275.,12.),
        };
        self.turn-=step;
        self.rise_turn-=step;
        self.depth_turn-=step;
        if self.turn<=0. {
            self.turn+=rng.range(lo,hi);
            self.desired.x=-self.vel.x.signum()*rng.range(0.52,1.27)*pace;
        }
        if self.rise_turn<=0. {
            self.rise_turn+=rng.range(lo*0.92,hi*1.14);
            self.desired.y=-self.vel.y.signum()*rng.range(0.50,1.13)*pace;
        }
        if self.depth_turn<=0. {
            self.depth_turn+=rng.range(0.35,0.92);
            self.depth_goal=-self.drift.signum()*rng.range(0.55,1.5);
        }
        self.vel=self.vel.lerp(self.desired,1.-(-step*response).exp());
        self.drift+=(self.depth_goal-self.drift)*(1.-(-step*if path==1{1.6}else{3.4}).exp());
        self.p+=self.vel*step;
    }
    fn limit(&mut self,bounds:V){
        for (p,v,goal,edge) in [(&mut self.p.x,&mut self.vel.x,&mut self.desired.x,bounds.x),
            (&mut self.p.y,&mut self.vel.y,&mut self.desired.y,bounds.y)] {
            if p.abs()>edge {
                *p=p.clamp(-edge,edge);
                *v=-p.signum()*v.abs();*goal=-p.signum()*goal.abs();
            }
        }
    }
}

#[derive(Default)]
struct OrbitFlight {
    angle:f32, rate:f32, target_rate:f32, offset:V, goal:V, turn:f32,
    vertical:f32, radial:f32, lead:f32, travel:f32,
}
impl OrbitFlight {
    fn advance(&mut self, rng:&mut Rng, step:f32, path:usize){
        // Independent clocks avoid tying altitude and depth changes to a lap.
        let (lo,hi,pace,response)=match path {
            1=>(0.52,1.04,0.58,6.),2=>(0.42,0.88,0.86,7.),
            3=>(0.30,0.71,1.10,12.),4=>(0.24,0.63,1.18,14.),
            5=>(0.18,0.43,1.06,22.),_=>(0.32,0.68,1.,13.),
        };
        self.turn-=step; self.vertical-=step; self.radial-=step;
        if self.turn<=0. {
            if self.lead==0. {self.lead=if rng.usize(2)==0{-1.}else{1.};}
            // Short cuts back across the player's view, interleaved with longer
            // sweeps. Preserve 360° coverage rather than oscillating in one spot.
            if self.travel*self.lead>std::f32::consts::TAU {
                self.lead= -self.lead; self.travel=0.;
            }
            let forward=self.target_rate*self.lead<=0.;
            self.turn+=if forward {rng.range(hi*0.94,hi*1.38)}else{rng.range(lo*0.74,lo*1.18)};
            self.target_rate=self.lead*pace*if forward{rng.range(1.03,1.34)}else{-rng.range(0.67,1.03)};
            if self.rate==0. {self.rate=self.target_rate;}
        }
        if self.vertical<=0. {
            self.vertical+=rng.range(lo,hi*1.17);
            self.goal.y=if self.offset.y<1.1 {rng.range(2.4,4.2)}else{rng.range(-1.28,0.15)};
        }
        if self.radial<=0. {
            self.radial+=rng.range(0.40,0.89);
            self.goal.x=if self.offset.x< -0.5 {rng.range(0.32,1.18)}else{rng.range(-2.2,-1.15)};
        }
        self.rate+=(self.target_rate-self.rate)*(1.-(-step*response).exp());
        self.travel+=step*self.rate;
        self.angle=(self.angle+step*self.rate)%std::f32::consts::TAU;
        let dy=step*6.6*pace;
        let dx=step*4.2*pace;
        self.offset.y+=(self.goal.y-self.offset.y).clamp(-dy,dy);
        self.offset.x+=(self.goal.x-self.offset.x).clamp(-dx,dx);
    }
}
pub struct Spark {pub p:P,pub age:f32,pub good:bool}
pub struct Run {
    orbit:OrbitFlight,core:V,core_goal:V,core_turn:f32,shield_timer:f32,shield:bool,
    pub orbit_streak:u32,
    pub map:MapDef,pub player:PlayerState,
    pub key:Key,pub balls:Vec<Ball>,pub sparks:Vec<Spark>,pub score:Score,
    pub pre:f32,pub time:f32,pub paused:bool,pub over:bool,pub chain:u32,pub active:usize,
    pub wave:u32,pub mode:usize,pub weapon:Weapon,pub yaw:f32,pub pitch:f32,
    pub last_hit:i8,pub beat:i32,pub duel_round:i32,pub phase:usize,pub traitor:usize,
    rng:Rng, reaction_sum:f64, reactions:u32, turn:f32, next_beat:f32,penalty:i32,
}
impl Run {
    pub fn new(mut key:Key,seed:u64)->Self{
        key.spec.sanitize();
        let spec=key.spec;
        let mut run=Self{map:arena(spec.arena()),player:PlayerState::new(0,"",P::new(0.,0.,20.),0.),
            orbit:Default::default(),core:V::new(0.48,0.),core_goal:V::ZERO,core_turn:0.,shield_timer:1.3,shield:false,
            key,orbit_streak:0,balls:Vec::with_capacity(64),sparks:Vec::with_capacity(24),score:Default::default(),
            pre:3.0,time:0.0,paused:false,over:false,chain:0,active:0,wave:1,mode:spec.kind,
            weapon:Weapon::new(seed),yaw:0.0,pitch:0.20,last_hit:0,beat:-1,duel_round:-1,phase:0,traitor:usize::MAX,
            rng:Rng::new(seed),reaction_sum:0.0,reactions:0,turn:1.6,next_beat:0.0,penalty:0};
        if spec.kind==MIX {run.mode=CLICK;}
        if spec.kind==ORBIT {
            run.player.place_at(P::new(0.,0.,1.),0.);
            run.pitch=((3.2-run.player.eye().y)/10.).atan();
        }
        if spec.kind!=DUEL {run.populate();}
        run
    }
    fn populate(&mut self){
        self.balls.clear();
        for i in 0..self.key.spec.count as usize {
            self.balls.push(Ball::default());self.spawn(i,true);
        }
    }
    fn spawn(&mut self,i:usize,initial:bool){
        let s=self.key.spec;
        let mode=self.mode;
        let rng=&mut self.rng;
        let mut b=Ball::default();
        let size=s.size as f32*0.01;
        if mode==ORBIT {
            self.balls[i]=Ball{r:30.*size,hp:1,..Default::default()};
            return;
        }
        b.depth=if mode==DUEL {0.5}else{rng.range(0.,1.)};
        b.base=match mode {
            BOSS=>108.0, MICRO=>9.0, CLICK|CHAOS|MAD=>rng.range(18.0,39.0),
            REACT|DUEL=>38.0, TRACK=>36.0,_=>29.0,
        }*size;
        b.r=b.base.clamp(4.0,if mode==BOSS {165.0}else{79.0});
        b.base=b.r;
        let bounds=if mode==MICRO {V::new(120.,72.)} else {V::new(640.-b.r,282.-b.r)};
        for _ in 0..20 {
            b.p=V::new(rng.range(-bounds.x,bounds.x),rng.range(-bounds.y,bounds.y));
            if self.balls.iter().enumerate().all(|(j,o)| j==i||(o.p-b.p).length_squared()>(b.r+o.r+9.).powi(2)){break;}
        }
        b.gravity=rng.range(420.,890.);
        b.vel=V::new(rng.range(115.,260.)*if rng.usize(2)==0{-1.}else{1.},rng.range(-180.,180.));
        b.path=if s.path!=0 {s.path} else {match mode {
            TRACK=>0, SWITCH|DISCO|COMBO|TRAITOR|BOSS|SPEED=>2, CHAOS|MAD=>2+rng.usize(5),POP|APOC=>6,_=>1,
        }};
        if b.path==6 {
            b.p.y=248.-b.r;
            b.vel.y=-(2.*b.gravity*rng.range(150.,400.)).sqrt();
        }
        if b.path==1 {b.vel*=0.22;}
        if mode==DUEL {
            b.vel=V::new(rng.range(0.,6.28),rng.range(0.,6.28));
            b.desired=V::new(rng.range(5.2,9.3),rng.range(5.6,10.2));
            b.depth_goal=rng.range(4.1,7.5);
        }
        b.home=b.p;
        b.hp=match mode {TRACK=>12,SWITCH=>3,BOSS=>18,_=>1};
        b.trap=mode==RED && i%3==1;
        let gap=s.interval as f32/1000.;
        b.wait=match mode {
            REACT=>rng.range(0.28,1.7)+gap,
            DUEL=>rng.range(0.4,1.3),
            _ if initial=>0.,
            _=>gap,
        };
        self.balls[i]=b;
    }
    // Keep enough clearance for the entire orbit even at the largest size.
    pub fn constrain_orbit(&mut self){
        let p=&mut self.player.pos;
        let offset=P::new(p.x,0.,p.z-1.);
        if offset.length_squared()>25. {
            let bounded=offset.normalized()*5.;
            p.x=bounded.x;p.z=bounded.z+1.;
        }
    }
    fn orbit_position(&self)->P {
        let (angle,distance,lift)=(self.orbit.angle,10.+self.orbit.offset.x,self.orbit.offset.y);
        P::new(self.player.pos.x+distance*angle.sin(),3.2+lift,self.player.pos.z-distance*angle.cos())
    }
    pub fn center(&self,b:&Ball)->P {
        if self.mode==ORBIT {return self.orbit_position();}
        let drift=b.drift;
        let y=7.0-b.p.y/45.;
        match self.key.spec.arena() {
            2=>P::new(b.p.x/43.,y,-1.-b.depth*14.+drift),
            3=>{
                let angle=b.p.x/640.*0.78;
                let radius=24.+b.depth*4.;
                P::new(angle.sin()*radius,y,16.-angle.cos()*radius+drift)
            }
            _=>P::new(b.p.x/45.,y,-4.-b.depth*3.+drift),
        }
    }
    pub fn radius(&self,b:&Ball)->f32 {b.r/45.}
    pub fn look(&mut self,dx:f32,dy:f32){
        self.yaw-=dx;
        let rise=self.weapon.kick.rise.to_radians();
        self.pitch=(self.pitch+rise-dy).clamp(-1.5533,1.5533)-rise;
    }
    pub fn release(&mut self){
        self.orbit_streak=0;
        self.weapon.release(&mut self.yaw,&mut self.pitch);
    }
    pub fn boss_core(&self)->(P,f32,bool){
        let b=self.balls[0];
        let radius=self.radius(&b);
        let r=radius*(0.32-self.phase as f32*0.055);
        let z=(1.-self.core.length_squared()).sqrt()+0.03;
        (self.center(&b)+P::new(self.core.x,self.core.y,z)*radius,r.max(0.11),!self.shield)
    }
    pub fn tick(&mut self, dt:f32, held:bool, tap:bool, crouch:bool){
        self.last_hit=0;
        if self.paused||self.over{return;}
        let mut dt=dt;
        if self.pre>0.0 {
            self.pre-=dt;
            if self.pre>0.0 {return;}
            dt=-self.pre;self.pre=0.;
        }
        self.time+=dt;
        let s=self.key.spec;
        self.score.elapsed_ms=(self.time*1000.).round() as u32;
        if s.seconds>0&&self.time>=s.seconds as f32{
            if s.kind==DUEL && !self.balls.is_empty(){self.miss(P::ZERO,0);}
            self.time=s.seconds as f32;
            self.score.elapsed_ms=s.seconds as u32*1000;
            self.over=true;return;
        }
        if s.kind==DUEL {
            let round=(self.time/2.5) as i32;
            if self.duel_round!=round {
                if self.duel_round>=0 && !self.balls.is_empty(){self.miss(P::ZERO,0);}
                self.duel_round=round;
                self.balls=vec![Ball::default()];
                self.spawn(0,true);
                self.balls[0].wait-=self.time%2.5;
                self.balls[0].wait+=dt;
            }
        }
        if s.kind==MIX {
            let next=[CLICK,POP,SWITCH,FLICK,TRACK,MICRO,REACT,PRECISION][(self.time/8.) as usize%8];
            if next!=self.mode{self.mode=next;self.active=0;self.populate();}
        }
        let mode=self.mode;
        if mode==DISCO && self.time>=self.next_beat {self.beat+=1;self.next_beat+=0.25;}
        if mode==TRAITOR {
            self.turn-=dt;
            if self.turn<=0. {
                self.traitor=self.rng.usize(self.balls.len());
                self.turn=self.rng.range(1.3,2.9);
            }
        }
        self.wave=match mode {APOC=>1+self.score.hits/8,MAD=>1+(self.time/10.) as u32,_=>1};
        let growth=match mode {APOC=>1.+(self.wave-1) as f32*0.14,MAD=>1.+self.time/90.,_=>1.};
        let speed=s.speed as f32*0.01*growth.min(4.0);
        // A stalled frame must not throw all targets into the same corner.
        // Keep elapsed time and the duel clock authoritative.
        let motion=dt.min(0.08)*speed;
        if mode==ORBIT {self.orbit.advance(&mut self.rng,motion,s.path);}
        if mode==BOSS {
            self.shield_timer-=dt;
            if self.shield_timer<=0. {
                self.shield=!self.shield;
                self.shield_timer=if self.shield{self.rng.range(0.18,0.46)}else{self.rng.range(1.02,2.1)};
            }
            self.core_turn-=motion;
            if self.core_turn<=0. {
                let angle=self.rng.range(0.,std::f32::consts::TAU);
                self.core_goal=V::new(angle.sin(),angle.cos())*self.rng.range(0.26,0.55);
                self.core_turn=self.rng.range(0.26,0.68);
            }
            self.core=self.core.lerp(self.core_goal,1.-(-motion*(2.+self.phase as f32)).exp());
        }
        for i in 0..self.balls.len() {
            let b=&mut self.balls[i];
            if b.wait>0.0 {
                b.wait-=dt;
                if b.wait<=0.0 {b.age=-b.wait;}
                if mode!=DUEL || b.wait>0. {continue;}
            }else{b.age+=dt;}
            if mode==ORBIT {continue;}
            if mode==DUEL {
                // Evaluate the same short, seeded swerves on both peers, even
                // when one player has already hit the target or renders faster.
                let t=b.age;
                let raw=b.home+V::new(32.*(b.vel.x+b.desired.x*t+0.6*(t*3.).sin()).sin(),
                    29.*(b.vel.y+b.desired.y*t+0.5*(t*4.).sin()).sin());
                b.drift=0.85*(b.depth_goal*t+b.vel.y).sin();
                let reflect=|x:f32,limit:f32|limit-(x.abs()-limit).abs();
                b.p=V::new(raw.x.signum()*reflect(raw.x,640.-b.r),raw.y.signum()*reflect(raw.y,282.-b.r));
                continue;
            }
            if mode==FLICK && b.age>1.55-0.27*s.level as f32 {
                let ball=*b;let p=self.center(&ball);self.miss(p,0);self.spawn(i,false);continue;
            }
            if mode==PRECISION {b.r=(b.base*0.94f32.powi(self.score.hits.min(30) as i32)).max(4.);}
            if mode==MAD {b.r=(b.base/growth.sqrt()).max(7.);}
            let turncoat=mode==TRAITOR && self.traitor==i;
            if mode==TRAITOR {b.r=b.base*if turncoat{0.58}else{1.0};}
            let path=if turncoat{3}else{b.path};
            let step=motion*if mode==BOSS{1.+0.34*self.phase as f32}else{1.};
            match path {
                6=>{
                    b.turn-=step;
                    if b.turn<=0. {
                        b.turn=self.rng.range(0.18,0.56);
                        b.desired.x=-b.vel.x.signum()*self.rng.range(125.,340.);
                        b.depth_goal=-b.drift.signum()*self.rng.range(0.55,1.5);
                    }
                    b.vel.x+=(b.desired.x-b.vel.x)*(1.-(-step*10.).exp());
                    b.drift+=(b.depth_goal-b.drift)*(1.-(-step*3.4).exp());
                    b.p+=b.vel*step;
                    b.vel.y+=b.gravity*step;
                    if b.p.y>270.-b.r {
                        b.p.y=270.-b.r;
                        b.gravity=self.rng.range(420.,890.);
                        b.vel.y=-(2.*b.gravity*self.rng.range(135.,470.)).sqrt();
                        if mode==APOC {b.vel.x=self.rng.range(-350.,350.);}
                    }
                }
                _=>b.steer(&mut self.rng,path,step),
            }
            b.limit(if mode==MICRO{V::new(120.,72.)}else{V::new(662.-b.r,292.-b.r)});
        }
        self.weapon.advance(dt,held,self.key.weapon);
        let single=matches!(mode,CLICK|REACT|DUEL|FLICK|MICRO|PRECISION|RED);
        if tap || (held&&!single) {
            if let Some(dir)=self.weapon.fire(self.yaw,self.pitch,self.key.weapon,
                if crouch&&self.player.grounded{self.player.crouch_amt}else{0.}){
                self.shoot_ray(self.player.eye(),dir);
                if !held {self.release();}
            }
        }
        if self.weapon.kick.burst_len()>0 {self.look(0.,0.);}
        for spark in &mut self.sparks {spark.age+=dt;}
        self.sparks.retain(|p|p.age<0.34);
    }
    fn miss(&mut self,p:P,penalty:i32){
        self.score.misses+=1;
        let debit=self.score.points.min(penalty);
        self.score.points-=debit;
        self.penalty=(self.penalty+penalty-debit).min(1000);
        self.chain=0;self.orbit_streak=0;self.last_hit=-1;
        self.sparks.push(Spark{p,age:0.,good:false});
    }
    pub fn shoot_ray(&mut self,origin:P,dir:P){
        let mode=self.mode;
        if mode==DUEL && self.balls.is_empty(){return;}
        let mut distance=self.map.raycast(origin,dir,100.);
        let mut found=None;
        let mut core_hit=false;
        for (i,b) in self.balls.iter().enumerate().filter(|(_,b)|b.visible()) {
            let t=if b.trap {ray_cube(origin,dir,self.center(b),self.radius(b))}
                else{ray_sphere(origin,dir,self.center(b),self.radius(b))};
            if let Some(t)=t.filter(|t|*t<distance){distance=t;found=Some(i);}
        }
        if mode==BOSS {
            let (core,r,open)=self.boss_core();
            if open {
                if let Some(t)=ray_sphere(origin,dir,core,r).filter(|t|*t<distance){
                    distance=t;found=Some(0);core_hit=true;
                }
            }
        }
        let p=origin+dir*distance;
        let Some(i)=found else {
            self.miss(p,if matches!(mode,DUEL|REACT){100}else{0});return;
        };
        let b=self.balls[i];
        if b.trap {self.miss(p,200);self.spawn(i,false);return;}
        if mode==SWITCH&&i!=self.active {self.miss(p,0);return;}
        if mode==BOSS&&!core_hit {self.miss(p,0);return;}
        self.score.hits+=1;self.chain+=1;self.score.best_chain=self.score.best_chain.max(self.chain);
        if mode==ORBIT {self.orbit_streak+=1;}
        if (mode!=ORBIT || self.score.hits==1) && b.hp==match mode{TRACK=>12,SWITCH=>3,BOSS=>18,_=>1} {
            self.reactions+=1;
            self.reaction_sum+=b.age as f64*1000.;
            self.score.reaction_ms=(self.reaction_sum/self.reactions as f64).round() as u32;
        }
        let points=match mode {
            ORBIT=>if self.orbit_streak>1 {15}else{10},
            REACT|DUEL=>(1000.-b.age*550.).clamp(50.,1000.) as i32,
            COMBO=>100*(1+(self.chain-1)/3).min(8) as i32,
            TRACK=>15,TRAITOR if self.traitor==i=>350,BOSS=>200,_=>100,
        };
        let debit=self.penalty.min(points);
        self.penalty-=debit;
        let points=points-debit;
        self.score.points=self.score.points.saturating_add(points);
        self.last_hit=1;
        self.sparks.push(Spark{p,age:0.,good:true});
        if mode==ORBIT {return;}
        if mode==DUEL {self.balls.clear();return;}
        self.balls[i].hp-=1;
        if mode==BOSS {self.phase=((18-self.balls[i].hp)/6).min(2) as usize;}
        if self.balls[i].hp>0 {return;}
        if mode==BOSS||mode==SPEED&&self.score.hits>=self.key.spec.goal as u32{
            self.score.cleared=true;self.over=true;return;
        }
        if mode==SWITCH {
            self.active=(i+1+self.rng.usize(self.balls.len()-1))%self.balls.len();
            self.balls[self.active].age=0.;self.balls[self.active].wait=0.;
        }
        if self.traitor==i {self.traitor=usize::MAX;}
        self.spawn(i,false);
    }
}

/// Slab test for the red cube; visual and collision use the same half extent.
fn ray_cube(o:P,d:P,c:P,r:f32)->Option<f32>{
    let mut near=0f32;let mut far=100f32;
    for (x,v,center) in [(o.x,d.x,c.x),(o.y,d.y,c.y),(o.z,d.z,c.z)]{
        if v.abs()<1e-8 {if (x-center).abs()>r{return None;}}
        else{
            let a=(center-r-x)/v;let b=(center+r-x)/v;
            near=near.max(a.min(b));far=far.min(a.max(b));
            if near>far{return None;}
        }
    }
    Some(near)
}

pub fn arena(room:usize)->MapDef {
    let mut solids=vec![
        Obstacle::new(-23.,0.,0.5,26.,19.,0),Obstacle::new(23.,0.,0.5,26.,19.,0),
        Obstacle::new(0.,-24.,23.,0.5,19.,0),Obstacle::new(0.,26.,23.,0.5,19.,0)];
    match room {
        2=>{
            for side in [-1.,1.] {
                for (z,h) in [(12.,0.3),(3.,0.6),(-6.,0.9),(-16.,1.2)] {
                    solids.push(Obstacle::new(side*20.,z,2.,4.,h,6));
                    solids.push(Obstacle::new(side*21.8,z,0.45,0.65,13.,4));
                }
            }
        }
        3=>{
            for side in [-1.,1.] {
                for z in [-17.,-8.,1.,10.] {solids.push(Obstacle::new(side*22.,z,0.5,0.5,16.,4));}
            }
            solids.push(Obstacle::new(0.,24.,6.,0.8,0.45,6));
        }
        _=>{
            for side in [-1.,1.] {
                solids.push(Obstacle::new(side*21.,-8.,1.,13.,1.,6));
                for z in [-19.,-8.,3.,14.] {solids.push(Obstacle::new(side*22.,z,0.4,0.6,18.,4));}
            }
        }
    }
    MapDef{id:MapId::from_id(0),solids,spawn_candidates:vec![],player_spawns:vec![],
        static_spawns:vec![],lanes:vec![],micro_centers:vec![]}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(kind:usize)->Key {
        Key{revision:1,spec:Spec::preset(kind,1),weapon:Settings::default(),style:Style::default(),
            fov:95.,cm:30.,dpi:800.,cross_scale:1.}
    }

    fn hit(r:&mut Run,i:usize){
        let origin=r.player.eye();
        let target=r.center(&r.balls[i]);
        r.shoot_ray(origin,(target-origin).normalized());
    }

    #[test]
    fn tracking_reverses_laterally_vertically_and_in_depth(){
        for kind in [TRACK,ORBIT] {for seed in 1..=12 {for fps in [30,144] {
            let mut r=Run::new(key(kind),seed);r.pre=0.;
            let mut last=r.center(&r.balls[0]);
            let mut signs=[0i32;3];let mut turns=[0;3];
            let mut high=last.y;let mut low=last.y;
            for _ in 0..fps*10 {
                r.tick(1./fps as f32,false,false,false);
                let next=r.center(&r.balls[0]);
                let mut delta=next-last;
                if kind==ORBIT {
                    let a=V::new(last.x,last.z-1.);let b=V::new(next.x,next.z-1.);
                    delta.x=a.angle_to(b)*10.;delta.z=b.length()-a.length();
                }
                for (i,v) in [delta.x,delta.y,delta.z].into_iter().enumerate(){
                    if v.abs()*fps as f32>0.3 {
                        let sign=v.signum() as i32;
                        if signs[i]==-sign {turns[i]+=1;}
                        signs[i]=sign;
                    }
                }
                high=high.max(next.y);low=low.min(next.y);last=next;
            }
            assert!(turns.iter().all(|n|*n>=7),"mode {kind}, seed {seed}: {turns:?}");
            assert!(high-low>1.,"vertical span: {}",high-low);
        }}}
    }

    #[test]
    fn orbit_survives_full_turns_with_real_shots_and_bonuses(){
        for fps in [30,60,144] {
            let mut r=Run::new(key(ORBIT),11);
            r.pre=0.;
            let dt=1./fps as f32;
            let mut behind=false;
            for _ in 0..fps*16 {
                let center=r.center(&r.balls[0]);
                let d=(center-r.player.eye()).normalized();
                behind|=d.z>0.95;
                r.yaw=(-d.x).atan2(-d.z);
                r.pitch=d.y.asin();
                r.tick(dt,true,false,false);
                assert!(r.balls.len()==1 && r.balls[0].visible() && !r.over);
            }
            assert!(behind && r.score.hits>=150 && r.score.misses==0);
            assert_eq!(r.score.points,10+15*(r.score.hits as i32-1));
            assert!(r.score.reaction_ms<50);
            let before=r.score.points;
            r.release();
            hit(&mut r,0);
            assert_eq!(r.score.points,before+10);
            r.shoot_ray(r.player.eye(),P::UP);
            assert_eq!(r.orbit_streak,0);
            hit(&mut r,0);
            assert_eq!(r.score.points,before+20);
        }
    }

    #[test]
    fn orbit_never_clips_the_arena_at_max_size_and_speed(){
        for room in 1..=3 {for path in 0..ORBIT_PATHS.len(){
            let mut k=key(ORBIT);
            k.spec.room=room;k.spec.path=path;k.spec.size=250;k.spec.speed=400;
            k.spec.count=64;
            let mut r=Run::new(k,1);
            r.pre=0.;
            for frame in 0..300 {
                let a=frame as f32*0.04;
                r.player.pos=P::new(a.sin()*30.,0.,a.cos()*30.);
                r.constrain_orbit();
                r.tick(1./60.,false,false,false);
                assert_eq!(r.balls.len(),1);
                let ball=&r.balls[0];
                let p=r.center(ball);
                assert!(p.y>=r.radius(ball));
                assert!(crate::map::has_los(&r.map,r.player.eye(),p));
                assert!(p.x.abs()+r.radius(ball)<18. && p.z.abs()+r.radius(ball)<20.);
                assert_eq!(r.score.points,0);
            }
        }}
    }

    #[test]
    fn movement_depends_on_random_decisions_after_spawn_in_every_scenario(){
        for kind in 0..MODES.len(){
            let mut k=key(kind);
            k.spec.count=1;
            let mut a=Run::new(k.clone(),231);
            let mut b=Run::new(k,231);
            a.pre=0.;b.pre=0.;
            // Same initial placement, different subsequent steering and signals.
            b.rng=Rng::new(834);
            let mut separation=0f32;
            for _ in 0..300 {
                a.tick(1./60.,false,false,false);b.tick(1./60.,false,false,false);
                if let (Some(left),Some(right))=(a.balls.first(),b.balls.first()){
                    if left.visible()&&right.visible(){
                        separation=separation.max((a.center(left)-b.center(right)).length());
                    }
                }
            }
            assert!(separation>0.1,"unchanged motion: {kind}");
        }
    }

    #[test]
    fn catalog_runs_and_targets_stay_reachable() {
        for kind in 0..MODES.len() {
            let mut k=key(kind);
            if !matches!(kind,DUEL|BOSS) {k.spec.count=64;k.spec.speed=400;}
            let mut run=Run::new(k,73);
            run.pre=0.;
            for frame in 0..1200 {
                run.tick(1./60.,frame%3==0,frame%11==0,false);
                for b in &run.balls {
                    assert!(b.r>=4. && b.p.x.abs()+b.r<=704. && b.p.y.abs()+b.r<=325.,
                        "mode {kind} position {:?} size {}",b.p,b.r);
                }
                assert!(run.sparks.len()<=128);
            }
            assert!(!run.over && run.time>19.);
        }
    }

    #[test]
    fn sprint_finishes_on_last_hit_and_timeouts_are_not_records(){
        let mut book=Library::default();
        let mut k=key(SPEED);
        k.spec.goal=2;
        let mut r=Run::new(k.clone(),54);
        r.tick(3.0,false,false,false);
        r.tick(0.5,false,false,false);
        hit(&mut r,0);
        assert!(!r.over);
        r.tick(0.375,false,false,false);
        hit(&mut r,1);
        r.tick(9.,false,false,false);
        assert!(r.over && r.score.cleared);
        assert_eq!(r.score.elapsed_ms,875);
        assert!(book.record(k.clone(),r.score).0);
        let mut fail=Run::new(k.clone(),42);
        fail.tick(34.,false,false,false);
        assert!(fail.over && !fail.score.cleared);
        assert!(!book.record(k.clone(),fail.score).0);
        assert_eq!(book.find(&k).unwrap().best.elapsed_ms,875);
        k.spec.seconds=0;
        let mut endless=Run::new(k,7);
        endless.tick(60.,false,false,false);
        assert!(!endless.over);
        hit(&mut endless,1);
        hit(&mut endless,2);
        assert!(endless.over&&endless.score.cleared);
    }

    #[test]
    fn no_false_records_when_settings_change_or_profile_reloads(){
        let mut book=Library::default();
        let k=key(CLICK);
        book.slots.push((k.spec,k.style,k.weapon));
        for value in (1..=15).rev(){
            book.record(k.clone(),Score{points:value*100,hits:1,..Default::default()});
        }
        let mut restored:Library=serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
        restored.sanitize();
        assert_eq!(restored.slots,book.slots);
        assert_eq!(restored.badges,1);
        let h=restored.find(&k).unwrap();
        assert_eq!(h.recent.len(),10);
        assert_eq!(h.best.points,1500);
        let mut altered=k.clone();altered.spec.interval+=25;
        assert!(restored.find(&altered).is_none());
        let mut altered=k.clone();altered.weapon.recoil=true;
        assert!(restored.find(&altered).is_none());
        let mut altered=k.clone();altered.spec.size+=5;
        assert!(restored.find(&altered).is_none());
        let mut altered=k.clone();altered.style.theme=5;
        assert!(restored.find(&altered).is_none());
    }

    #[test]
    fn reaction_duel_has_same_schedule_even_with_different_input_and_fps() {
        let mut a=Run::new(key(DUEL),421);
        let mut b=Run::new(key(DUEL),421);
        a.pre=0.;b.pre=0.;
        for n in 0..10 {
            for _ in 0..90 {a.tick(1./60.,false,false,false);}
            for _ in 0..216 {b.tick(1./144.,false,false,false);}
            assert_eq!(a.duel_round,n);
            assert!((a.balls[0].p-b.balls[0].p).length()<0.5);
            assert!(a.balls[0].visible() && b.balls[0].visible());
            assert!((a.balls[0].age-b.balls[0].age).abs()<0.003);
            hit(&mut a,0);
            for _ in 0..60 {a.tick(1./60.,false,false,false);}
            for _ in 0..144 {b.tick(1./144.,false,false,false);}
        }
        a.tick(0.01,false,false,false);b.tick(0.01,false,false,false);
        assert!(a.over&&b.over);
        assert_eq!(a.score.hits,10);
        assert_eq!(b.score.misses,10);
        assert!(a.score.points>b.score.points);
    }

    #[test]
    fn boss_core_shield_chain_trap_and_wave_rules(){
        let mut r=Run::new(key(BOSS),314);
        r.shield=true;
        r.shoot_ray(r.player.eye(),(r.boss_core().0-r.player.eye()).normalized());
        assert_eq!(r.score.hits,0);
        r.shield=false;
        for i in 1..=18 {
            r.shoot_ray(r.player.eye(),(r.boss_core().0-r.player.eye()).normalized());
            assert_eq!(r.phase,(i/6).min(2));
        }
        assert!(r.score.cleared && r.over);
        let mut r=Run::new(key(COMBO),42);
        for i in 0..4 {hit(&mut r,i);}
        assert_eq!(r.score.points,500);
        r.shoot_ray(r.player.eye(),P::UP);
        assert_eq!(r.chain,0);
        let mut r=Run::new(key(RED),42);
        hit(&mut r,1);
        assert_eq!((r.score.hits,r.score.misses),(0,1));
        let mut r=Run::new(key(APOC),51);
        r.pre=0.;
        r.score.hits=8;r.tick(0.1,false,false,false);
        assert_eq!(r.wave,2);
    }

    #[test]
    fn mouse_position_matches_hit_and_pause_stops_the_clock(){
        let mut r=Run::new(key(CLICK),99);
        r.pre=0.;
        let direction=(r.center(&r.balls[0])-r.player.eye()).normalized();
        r.look(r.yaw-(-direction.x).atan2(-direction.z),r.pitch-direction.y.asin());
        assert!((crate::sim::aim_dir(r.yaw,r.pitch)-direction).length()<0.001);
        r.tick(0.001,false,true,false);
        assert_eq!(r.score.hits,1);
        r.paused=true;r.tick(100.,true,true,false);
        assert_eq!(r.score.elapsed_ms,1);
        assert!(!r.over);
    }

    #[test]
    fn ray_stops_at_nearest_target_or_wall_in_all_rooms(){
        for room in 1..=3 {
            let mut k=key(CLICK);k.spec.room=room;k.spec.count=2;
            let mut r=Run::new(k,72);
            r.balls[0].p=V::ZERO;r.balls[1].p=V::ZERO;
            r.balls[0].depth=0.;r.balls[1].depth=1.;
            // Same ray in depth: the front object must win, regardless of vector order.
            r.player.pos.y=7.-crate::map::EYE_HEIGHT;
            r.shoot_ray(r.player.eye(),P::FORWARD);
            assert_eq!(r.score.hits,1);
            assert!(r.balls[0].wait>0. && r.balls[1].wait<=0.);
            let target=r.center(&r.balls[1]);
            let o=r.player.eye();
            r.map.solids.push(Obstacle::new(0.,10.,22.,0.4,18.,0));
            r.shoot_ray(o,(target-o).normalized());
            assert_eq!((r.score.hits,r.score.misses),(1,1));
            // Full rotations are valid, unlike a screen-space cursor.
            r.look(7.,0.);
            assert!(r.yaw < -6.);
        }
        assert!(ray_cube(P::new(0.9,0.9,5.),P::FORWARD,P::ZERO,1.).is_some());
        assert!(ray_sphere(P::new(0.9,0.9,5.),P::FORWARD,P::ZERO,1.).is_none());
    }

    #[test]
    fn training_geometry_keeps_player_inside_and_crouch_lowers_eye(){
        for room in 1..=3 {
            let mut k=key(TRACK);k.spec.room=room;
            let mut r=Run::new(k,1);
            for _ in 0..1200 {r.player.step_move(&r.map,P::FORWARD,false,false,1./60.);}
            assert!(r.player.pos.z>-23.5);
            let standing=r.player.eye().y;
            for _ in 0..120 {r.player.step_move(&r.map,P::ZERO,false,true,1./60.);}
            assert!(r.player.eye().y<standing-0.55);
        }
    }
}
