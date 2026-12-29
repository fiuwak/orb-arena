use super::*;
use crate::drills::*;
use UiAction::Hall as H;

const TINT:[(f32,f32,f32);6]=[(0.10,0.27,0.54),(0.14,0.95,1.),(1.,0.74,0.27),(1.,0.35,0.81),(0.8,0.94,1.),(0.65,1.,0.29)];
fn ink(st:Style)->Color {
    let (r,g,b)=TINT[if st.color==0{st.theme}else{st.color}];
    rgb(r,g,b)
}
fn bg(st:Style)->Color{
    let (r,g,b)=[(0.76,0.83,0.90),(0.022,0.064,0.13),(0.054,0.032,0.13),
        (0.12,0.04,0.16),(0.011,0.015,0.024),(0.065,0.17,0.23)][st.theme];
    let l=st.light as f32/100.;
    rgb((r*l).min(1.),(g*l).min(1.),(b*l).min(1.))
}
fn alpha(mut color:Color,a:f32)->Color {color.a=a;color}
fn ring(c:&mut Gd<Control>,p:Vector2,r:f32,tint:Color,width:f32){
    c.draw_circle_ex(p,r,tint).filled(false).width(width).antialiased(true).done();
}
fn backdrop(c:&mut Gd<Control>,r:Rect2,st:Style,time:f32,disco:bool){
    c.draw_rect(r,bg(st));
    let tint=ink(st);
    let w=r.size.x;let h=r.size.y;let o=r.position;
    let pitch=if w>600.{64.}else{28.};
    match st.theme {
        1|3=>{
            for i in 1..(w/pitch) as i32 {
                let x=i as f32*pitch;
                let dx=if st.theme==3 {(w*0.5-x)*0.67}else{0.};
                c.draw_line(o+v2(x,h),o+v2(x+dx,0.),alpha(tint,0.09));
            }
            for i in 1..(h/pitch) as i32 {
                let y=i as f32*pitch;
                c.draw_line(o+v2(0.,y),o+v2(w,y),alpha(tint,0.09));
            }
        }
        2|5=>{
            for i in 0..if w>600.{105}else{28} {
                let p=o+v2(5.+(i*1439%997) as f32/997.*(w-10.),5.+(i*709%937) as f32/937.*(h-10.));
                if st.theme==2 {c.draw_circle(p,0.8+(i%3) as f32*0.42,ca(0.76,0.84,1.,0.4));}
                else {c.draw_rect(Rect2::new(p,v2(4.,2.)),alpha(tint,0.22));}
            }
        }
        _=>{}
    }
    if disco {
        for i in 0..24 {
            let a=if st.pulse {0.5+0.28*(time*6.28+i as f32*0.7).sin()}else{0.48};
            let (r,g,b)=TINT[1+i%5];
            c.draw_rect(rect(o.x+i as f32*w/24.,o.y+h-6.,w/24.-2.,5.),ca(r,g,b,a));
        }
    }
}
fn orb(c:&mut Gd<Control>,p:Vector2,r:f32,st:Style,tint:Color){
    let outline=if st.theme==0 {rgb(0.06,0.12,0.20)}else{rgb(0.01,0.025,0.06)};
    if st.theme==1||st.theme==2 {c.draw_circle(p,r+4.,alpha(tint,0.15));}
    c.draw_circle(p,r+1.6,outline);
    c.draw_circle(p,r,tint);
    if r>7. {
        if st.theme==5{
            for side in [-1.,1.] {c.draw_circle(p+v2(side*r*0.32,-r*0.20),r*0.14,outline);}
            c.draw_line_ex(p+v2(-r*0.34,r*0.30),p+v2(r*0.34,r*0.22),outline).width(2.5).done();
        }else if st.theme==3 {
            c.draw_rect(rect(p.x-r*0.5,p.y-r*0.55,r*0.48,r*0.21),alpha(Color::WHITE,0.75));
        }else if st.theme!=0 {
            c.draw_circle(p+v2(-0.26*r,-0.32*r),r*0.32,alpha(Color::WHITE,0.35));
            ring(c,p,r*0.88,alpha(outline,0.24),1.3);
        }
    }
}
fn sight(c:&mut Gd<Control>,p:Vector2,st:Style,scale:f32){
    let bright=if st.theme==0 {rgb(1.,0.5,0.12)}else{Color::WHITE};
    if st.sight==1||st.sight==3 {
        for d in [Vector2::UP,Vector2::DOWN,Vector2::LEFT,Vector2::RIGHT] {
            let a=p+d*4.*scale;let b=p+d*11.*scale;
            c.draw_line_ex(a,b,Color::BLACK).width(4.).done();
            c.draw_line_ex(a,b,bright).width(2.).done();
        }
    }
    if st.sight==2 { ring(c,p,8.*scale,Color::BLACK,3.8);ring(c,p,8.*scale,bright,1.8); }
    if st.sight!=1 {c.draw_circle(p,3.4*scale,Color::BLACK);c.draw_circle(p,2.*scale,bright);}
}
fn best(app:&App,key:&Key)->String {
    let Some(h)=app.profile.hall.find(key) else{return "—".into()};
    if key.spec.kind==SPEED || key.spec.kind==BOSS&&h.best.cleared {
        if h.best.cleared {format!("{:.3} с",h.best.elapsed_ms as f32/1000.)}else{"—".into()}
    }else{format!("{}",h.best.points)}
}
// Text baselines are local to fixed bands. Use actual font widths rather than
// counting Cyrillic characters or letting a wrapped paragraph enter the footer.
fn caption(c:&mut Gd<Control>,font:&Gd<Font>,area:Rect2,mut size:i32,ink:Color,msg:&str){
    while size>13 && measure(font,size,msg)>area.size.x {size-=1;}
    let text=truncate(font,size,msg,area.size.x);
    text_l(c,font,area.position.x,area.position.y+area.size.y*0.5+size as f32*0.35,size,ink,&text);
}
fn description(c:&mut Gd<Control>,font:&Gd<Font>,area:Rect2,rows:usize,msg:&str){
    let mut size=15;
    let mut lines=wrap_lines(font,size,area.size.x,msg);
    while lines.len()>rows && size>13 {
        size-=1;lines=wrap_lines(font,size,area.size.x,msg);
    }
    let step=area.size.y/rows as f32;
    for (i,line) in lines.iter().take(rows).enumerate(){
        let last=if i+1==rows && lines.len()>rows {lines[i..].join(" ")}else{line.clone()};
        caption(c,font,rect(area.position.x,area.position.y+i as f32*step,area.size.x,step),size,muted(),&last);
    }
}
fn mode_card(app:&mut App,c:&mut Gd<Control>,r:Rect2,spec:Spec,slot:Option<usize>){
    let book=&app.profile.hall;
    let active=spec==book.selected;
    let hot=inside(r,app.mouse_pos);
    let mut key=app.drill_key(spec);
    if let Some(i)=slot {key.style=book.slots[i].1;key.weapon=book.slots[i].2;}
    let i=spec.kind;
    let x=r.position.x;let y=r.position.y;
    let col=match category(i){0=>accent(),1=>rgb(0.45,0.96,0.8),_=>rgb(1.,0.75,0.33)};
    let fh=app.f_head.clone();let fm=app.f_mono.clone();let fb=app.f_body.clone();
    c.draw_rect(r,if active||hot{ca(0.06,0.14,0.22,0.98)}else{ca(0.026,0.046,0.087,0.96)});
    c.draw_rect_ex(r,alpha(col,if active{0.94}else if hot{0.65}else{0.24})).filled(false).width(if active{2.}else{1.}).done();
    if active {corner_ticks(c,r,col,14.,3.);}
    let compact=r.size.y<145.;
    let label=if let Some(j)=slot {format!("СЛОТ {:02}  /  {} ЦЕЛ.",j+1,spec.count)}
        else{format!("{:02}  /  {}",catalog(category(i)).iter().position(|&k|k==i).unwrap_or(0)+1,LEVELS[spec.level].to_uppercase())};
    text_l(c,&fm,x+16.,y+if compact{19.}else{25.},12,col,&label);
    if slot.is_none(){
        for j in 0..4 {
            let h=5.+4.*j as f32;
            c.draw_rect(rect(x+r.size.x-48.+j as f32*8.,y+27.-h,5.,h),alpha(col,if j<=spec.level{0.9}else{0.22}));
        }
    }
    let width=r.size.x-32.;
    let (title_y,desc_y,rows)=if compact{(25.,52.,2)}else{(37.,68.,3)};
    caption(c,&fh,rect(x+16.,y+title_y,width,24.),20,text_col(),MODES[i].0);
    description(c,&fb,rect(x+16.,y+desc_y,width,18.*rows as f32),rows,MODES[i].1);
    let footer=y+r.size.y-39.;
    c.draw_rect(rect(x+16.,footer,width,1.),alpha(col,0.19));
    let pb=truncate(&fm,12,&format!("РЕКОРД  {}",best(app,&key)),width-90.);
    text_l(c,&fm,x+16.,footer+24.,12,col,&pb);
    app.zones.push(Zone{rect:r,action:H(if let Some(j)=slot{Cmd::Load(j)}else{Cmd::Pick(i)})});
    if let Some(j)=slot {button(app,c,rect(x+208.,y+8.,54.,28.),"×",H(Cmd::Delete(j)),Btn::Ghost);}
    if active&&slot.is_none(){button(app,c,rect(x+r.size.x-99.,footer+5.,84.,29.),"СТАРТ",H(Cmd::Start),Btn::Primary);}
}

pub fn menu(app:&mut App,c:&mut Gd<Control>,s:Vector2){
    let hint=if app.hall.page==2 {"TAB  ВКЛАДКА    /    ПРОБЕЛ  ВКЛ-ВЫКЛ    /    ENTER  СТАРТ"}else{"TAB  КАТЕГОРИЯ    /    ↑ ↓  СЦЕНАРИЙ    /    ENTER  СТАРТ"};
    sub_header(app,c,s,"ЗАЛ АИМА",if app.toast.is_some(){""}else{hint},H(Cmd::Back),"НАЗАД");
    let x=(s.x-1440.)*0.5;
    let fh=app.f_head.clone();let fm=app.f_mono.clone();let fb=app.f_body.clone();
    let cat=app.hall.category;
    let cfg=app.profile.hall.selected;
    for (i,name) in CATEGORIES.iter().enumerate(){
        button(app,c,rect(x+i as f32*216.,117.,208.,46.),name,H(Cmd::Category(i)),if i==cat{Btn::Primary}else{Btn::Secondary});
    }
    let card=|j:usize|rect(x+(j%3) as f32*289.,183.+(j/3) as f32*185.,274.,173.);
    if cat==3{
        if app.profile.hall.slots.is_empty(){
            text_l(c,&fh,x+12.,245.,25,text_col(),"Ваш первый пресет");
            text_wrap(c,&fb,x+12.,270.,690.,18,26.,muted(),"Выберите сценарий и настройте его справа. Кнопка «Сохранить» запомнит параметры, тему и оружие. Здесь доступно 9 слотов.");
        }
        for j in 0..app.profile.hall.slots.len(){let spec=app.profile.hall.slots[j].0;mode_card(app,c,card(j),spec,Some(j));}
    }else{
        for (j,&i) in catalog(cat).iter().enumerate(){
            let spec=if cfg.kind==i{cfg}else{Spec::preset(i,cfg.level)};
            let tile=if cat==0{rect(x+(j%2) as f32*432.,179.+(j/2) as f32*139.,420.,129.)}else{card(j)};
            mode_card(app,c,tile,spec,None);
        }
        if cat==2 {
            let r=rect(x,388.,850.,248.);
            panel(c,r,gold(),0.93);
            text_l(c,&fh,x+24.,430.,24,text_col(),"ДВА СПОСОБА ПРОВЕРИТЬ СЕБЯ");
            text_wrap(c,&fb,x+24.,460.,770.,18,25.,muted(),"Спринт: задайте число целей и лимит времени. При нуле секунд секундомер идёт до последнего попадания. Незавершённые попытки не побеждают.");
            text_wrap(c,&fb,x+24.,534.,770.,18,25.,muted(),"Дуэль: хост создаёт лобби, второй игрок подключается по IP. Десять одинаковых сигналов, по 2,5 с на раунд. Быстрые попадания дают больше очков, промах стоит 100.");
        }
    }
    if cat!=0 {
    panel(c,rect(x,752.,852.,112.),gold(),0.95);
    text_l(c,&fm,x+15.,776.,12,accent(),&format!("КОЛЛЕКЦИЯ ЗНАЧКОВ   {}/6",app.profile.hall.badges.count_ones()));
    for (i,name) in BADGES.iter().enumerate(){
        let open=app.profile.hall.badges&(1<<i)!=0;
        let px=x+20.+(i%3) as f32*276.;let py=803.+(i/3) as f32*31.;
        c.draw_circle(v2(px+4.,py-5.),5.,if open{green()}else{dim()});
        caption(c,&fb,rect(px+18.,py-16.,244.,22.),16,if open{text_col()}else{muted()},name);
    }
    }
    let x=x+880.;
    let page=app.hall.page;
    for (i,t) in ["ПАРАМЕТРЫ","ТЕМЫ","ОРУЖИЕ"].iter().enumerate(){
        button(app,c,rect(x+i as f32*189.,117.,181.,46.),t,H(Cmd::Page(i)),if i==page{Btn::Primary}else{Btn::Secondary});
    }
    if cfg.kind==DUEL {
        panel(c,rect(x,179.,560.,560.),accent(),0.95);
        text_l(c,&fh,x+28.,230.,26,text_col(),"ДУЭЛЬ РЕАКЦИЙ  /  1 × 1");
        text_wrap(c,&fb,x+28.,264.,495.,19,28.,muted(),"У обоих игроков одинаковые позиции, размер, время появления и оформление. Отдача и разброс выключены. Чувствительность мыши остаётся вашей.");
        text_l(c,&fm,x+28.,423.,15,accent(),&format!("10 СИГНАЛОВ  /  TCP {}  /  25 СЕК",app.port_buf));
        button(app,c,rect(x+28.,475.,504.,56.),"ПОДКЛЮЧИТЬСЯ К ДРУГУ",H(Cmd::Host),Btn::Secondary);
        text_wrap(c,&fb,x+28.,570.,490.,17,24.,muted(),"Сравниваем очки и точность после завершения обоих раундов. Время измеряется локально, без задержки сети.");
    }else if page==2 {super::hud::weapon_panel(app,c,x,179.);}
    else if page==1 {editor(app,c,x);}
    else {
        panel(c,rect(x,179.,560.,560.),accent(),0.96);
        caption(c,&fh,rect(x+22.,190.,516.,36.),23,text_col(),MODES[cfg.kind].0);
        let labels=["Сложность","Размер","Количество","Скорость","Траектория","Появление","Длительность","Цель спринта"];
        let values=[LEVELS[cfg.level].to_string(),format!("{}%",cfg.size),cfg.count.to_string(),format!("{}%",cfg.speed),
            if cfg.kind==ORBIT{ORBIT_PATHS[cfg.path]}else{PATHS[cfg.path]}.to_string(),
            if cfg.kind==ORBIT{"Без пауз".into()}else{format!("{} мс",cfg.interval)},if cfg.seconds==0{"Без таймера".into()}else{format!("{} с",cfg.seconds)},cfg.goal.to_string()];
        for i in 0..if cfg.kind==SPEED{8}else{7} {
            let y=235.+i as f32*51.;
            let disabled=(matches!(i,2|5)&&matches!(cfg.kind,BOSS|ORBIT))||(i==6&&cfg.kind==MAD);
            let col=if disabled{dim()}else{text_col()};
            text_l(c,&fb,x+24.,y+26.,18,col,labels[i]);
            text_c(c,&fm,x+392.,y+20.,15,col,&values[i]);
            for (off,d,t) in [(255.,-1,"−"),(484.,1,"+")]{
                button(app,c,rect(x+off,y,48.,39.),t,H(Cmd::Edit(i,d)),if disabled{Btn::Disabled}else{Btn::Secondary});
            }
        }
        if cfg.kind!=SPEED && cfg.kind!=MAD{
            for (i,(t,v)) in [("30 с",30),("60 с",60),("120 с",120),("∞",0)].iter().enumerate(){
                button(app,c,rect(x+22.+i as f32*130.,595.,122.,36.),t,H(Cmd::Edit(8,*v)),if cfg.seconds==*v{Btn::Primary}else{Btn::Secondary});
            }
        }
        button(app,c,rect(x+22.,656.,514.,40.),&format!("3D-АРЕНА: {}",ROOMS[cfg.room]),H(Cmd::Edit(9,1)),Btn::Secondary);
        text_l(c,&fm,x+22.,721.,12,accent(),"SHIFT + КЛИК / ШАГ ×10  ·  0 СЕК / БЕЗ ТАЙМЕРА");
    }
    let duel=cfg.kind==DUEL;
    button(app,c,rect(x,754.,195.,60.),"СОХРАНИТЬ",H(Cmd::Save),if duel{Btn::Disabled}else{Btn::Secondary});
    button(app,c,rect(x+205.,754.,355.,60.),if duel{"СОЗДАТЬ ДУЭЛЬ"}else{"НАЧАТЬ"},H(Cmd::Start),Btn::Primary);
    text_c(c,&fm,x+280.,844.,12,muted(),"РЕКОРДЫ СРАВНИВАЮТСЯ ПРИ ОДИНАКОВЫХ НАСТРОЙКАХ");
}

fn editor(app:&mut App,c:&mut Gd<Control>,x:f32){
    let st=app.profile.hall.style;
    panel(c,rect(x,179.,560.,560.),accent(),0.98);
    let r=rect(x+18.,195.,524.,126.);
    backdrop(c,r,st,app.time,app.profile.hall.selected.kind==DISCO);
    for i in 0..3 {
        let p=v2(x+135.+i as f32*143.,257.+(app.time*1.6+i as f32*2.).sin()*23.);
        orb(c,p,18.+i as f32*4.,st,ink(st));
    }
    sight(c,v2(x+280.,258.),st,app.profile.crosshair_scale);
    for (i,t) in THEMES.iter().enumerate(){
        button(app,c,rect(x+18.+(i%3) as f32*177.,332.+(i/3) as f32*44.,170.,38.),t,H(Cmd::Theme(i)),if st.theme==i{Btn::Primary}else{Btn::Secondary});
    }
    let opts=[format!("Цель: {}",["авто","циан","золото","роза","лёд","лайм"][st.color]),
        format!("Прицел: {}",["точка","крест","кольцо","плюс"][st.sight]),format!("Свет: {}%",st.light),
        format!("Эффекты: {}",["выкл","кольцо","искры"][st.fx]),format!("Звук: {}",["выкл","бас","клик","писк"][st.sound]),
        format!("Пульсация: {}",if st.pulse{"вкл"}else{"выкл"}),format!("Музыка: {}",if st.music{"вкл"}else{"выкл"})];
    for (i,t) in opts.iter().enumerate(){
        button(app,c,rect(x+18.+(i%2) as f32*266.,437.+(i/2) as f32*54.,257.,44.),t,H(Cmd::Style(i)),Btn::Secondary);
    }
    text_wrap(c,&app.f_body,x+22.,677.,514.,16,22.,muted(),"Щёлкайте для смены значения. Музыка и пульсация включаются только в режиме «Диско».");
}

fn time_label(ms:u32)->String{format!("{}:{:02}.{:03}",ms/60000,ms/1000%60,ms%1000)}
fn reaction(score:&Score)->String{if score.reaction_ms>0{format!("{} мс",score.reaction_ms)}else{"—".into()}}

pub fn play(app:&mut App,c:&mut Gd<Control>,s:Vector2){
    let Some(r)=&app.hall.run else{return};
    let mid=s*0.5;
    let st=r.key.style;
    let spec=r.key.spec;
    let sc=&r.score;
    let fm=app.f_mono.clone();let fh=app.f_head.clone();
    let x=mid.x-720.;
    c.draw_rect(rect(0.,0.,s.x,mid.y-340.),ca(0.012,0.023,0.051,0.88));
    c.draw_rect(rect(0.,mid.y+345.,s.x,105.),ca(0.012,0.023,0.051,0.88));
    let title=if spec.kind==MIX{format!("Mixed  /  {}",MODES[r.mode].0)}else{MODES[r.mode].0.to_owned()};
    text_l(c,&fh,x,mid.y-387.,25,text_col(),&title);
    let detail=match r.mode {
        SPEED=>format!("ЦЕЛИ  {} / {}",sc.hits,spec.goal),
        DUEL=>format!("СИГНАЛ  {} / 10",r.duel_round+1),
        BOSS=>format!("ФАЗА {} / 3    •    БРОНЯ  {}",r.phase+1,r.balls[0].hp),
        APOC|MAD=>format!("ВОЛНА  {}",r.wave),
        COMBO=>format!("БОНУС ×{}",(1+ r.chain/3).min(8)),
        SWITCH=>"СТРЕЛЯЙТЕ ПО ЦЕЛИ В КОЛЬЦЕ".into(),
        TRACK=>"УДЕРЖИВАЙТЕ ЛКМ".into(),
        ORBIT=>format!("ЗАЖИМ  {}    /    +{} ЗА ПОПАДАНИЕ",r.orbit_streak,if r.orbit_streak>0{15}else{10}),
        _=>format!("СЕРИЯ  {}",r.chain)
    };
    text_l(c,&fm,x,mid.y-358.,14,accent(),&detail);
    let ms=if spec.seconds==0{sc.elapsed_ms}else{(spec.seconds as u32*1000).saturating_sub(sc.elapsed_ms)};
    text_c(c,&fm,mid.x,mid.y-388.,34,if spec.seconds>0&&ms<5000{rgb(1.,0.65,0.3)}else{text_col()},&time_label(ms));
    text_r(c,&fm,x+1440.,mid.y-397.,15,muted(),"ОЧКИ");
    text_r(c,&fh,x+1440.,mid.y-363.,32,accent(),&format!("{}",sc.points));
    if r.pre>0. {
        text_c(c,&app.f_title,mid.x,mid.y,92,if st.theme==0{dark_text()}else{text_col()},&format!("{}",r.pre.ceil() as i32));
        text_c(c,&fh,mid.x,mid.y+82.,20,if st.theme==0{dark_text()}else{muted()},MODES[spec.kind].1);
    }else{
        if matches!(r.mode,REACT|DUEL)&&r.balls.iter().all(|b|!b.visible()){
            text_c(c,&fm,mid.x,mid.y-115.,18,if st.theme==0{dark_text()}else{muted()},"ЖДИТЕ СИГНАЛА");
        }
        if !r.paused {
            let p=mid;
            let focal=mid.y/(app.aim.fov(r.key.fov).to_radians()*0.5).tan();
            if r.key.weapon.spread {ring(c,p,(focal*r.key.weapon.radius().to_radians().tan()).max(4.),alpha(Color::WHITE,0.38),1.);}
            if r.mode==ORBIT {
                // Project the bearing onto the border when the target leaves the field of view.
                let delta=r.center(&r.balls[0])-r.player.eye();
                let (yaw,pitch)=r.weapon.kick.view(r.yaw,r.pitch);
                let forward=crate::sim::aim_dir(yaw,pitch);
                let right=Vector3::new(yaw.cos(),0.,-yaw.sin());
                let depth=delta.dot(forward);
                let mut bearing=v2(delta.dot(right),-delta.dot(right.cross(forward)));
                let edge=v2(mid.x-48.,310.);
                if depth<=0. {bearing=v2(if bearing.x<0.{-1.}else{1.},0.);}
                let scale=(bearing.x.abs()/edge.x).max(bearing.y.abs()/edge.y);
                if depth<=0. || scale*focal>depth {
                    let tip=mid+bearing/scale;
                    let dir=bearing.normalized();
                    for sign in [-1.,1.] {
                        let end=tip-dir*16.+v2(-dir.y,dir.x)*sign*10.;
                        c.draw_line_ex(tip,end,Color::BLACK).width(7.).done();
                        c.draw_line_ex(tip,end,gold()).width(4.).done();
                    }
                }
            }
            sight(c,p,st,r.key.cross_scale);
            if let Some(hit)=r.sparks.last().filter(|h|h.good&&h.age<0.12){
                for side in [-1.,1.]{
                    c.draw_line_ex(p+v2(7.,side*7.),p+v2(12.,side*12.),alpha(Color::WHITE,1.-hit.age/0.12)).width(2.).done();
                    c.draw_line_ex(p-v2(7.,side*7.),p-v2(12.,side*12.),alpha(Color::WHITE,1.-hit.age/0.12)).width(2.).done();
                }
            }
        }
    }
    let labels=[("ТОЧНОСТЬ",format!("{:.1}%",sc.accuracy())),("ПОПАДАНИЯ",sc.hits.to_string()),
        ("ПРОМАХИ",sc.misses.to_string()),("ПЕРВЫЙ ХИТ",reaction(sc)),("ЛУЧШАЯ СЕРИЯ",sc.best_chain.to_string())];
    for (i,(lab,v)) in labels.iter().enumerate(){
        let px=x+222.*i as f32;
        text_l(c,&fm,px,mid.y+379.,12,muted(),lab);
        text_l(c,&fh,px,mid.y+410.,24,text_col(),v);
    }
    text_r(c,&fm,x+1440.,mid.y+370.,12,muted(),if app.aim.held{"ПРИЦЕЛ  ×1.6"}else{"ПКМ / ПРИЦЕЛ"});
    text_r(c,&fm,x+1440.,mid.y+391.,12,muted(),"ESC / ПАУЗА");
    if app.profile.show_fps {text_r(c,&fm,x+1440.,mid.y+411.,13,accent(),&format!("{:.0} FPS",app.fps));}
    if r.paused{
        draw_overlay(c,s,0.85);
        panel(c,rect(mid.x-260.,mid.y-192.,520.,384.),accent(),0.98);
        text_c(c,&fh,mid.x,mid.y-142.,28,text_col(),if app.in_online{"ДУЭЛЬ ПРОДОЛЖАЕТСЯ"}else{"ПАУЗА"});
        button(app,c,rect(mid.x-224.,mid.y-92.,448.,52.),"ПРОДОЛЖИТЬ",H(Cmd::Pause),Btn::Primary);
        if !app.in_online {
            button(app,c,rect(mid.x-224.,mid.y-25.,448.,52.),"ЗАНОВО",H(Cmd::Again),Btn::Secondary);
            button(app,c,rect(mid.x-224.,mid.y+40.,448.,52.),if spec.seconds==0{"ЗАВЕРШИТЬ И СОХРАНИТЬ"}else{"ИТОГ БЕЗ РЕКОРДА"},H(Cmd::Finish),Btn::Secondary);
        }
        button(app,c,rect(mid.x-224.,mid.y+108.,448.,48.),"ВЫЙТИ ИЗ ПОПЫТКИ",H(Cmd::Back),Btn::Danger);
    }
}

pub fn report(app:&mut App,c:&mut Gd<Control>,s:Vector2){
    let Some(r)=app.hall.run.as_ref() else{return};
    let sc=&r.score;let k=r.key.spec.kind;
    let cx=s.x/2.;let x=cx-560.;let y=s.y/2.-346.;
    let fh=app.f_head.clone();let fm=app.f_mono.clone();
    c.draw_rect(Rect2::new(Vector2::ZERO,s),rgb(0.012,0.029,0.06));
    panel(c,rect(x,y,1120.,692.),accent(),0.96);
    text_l(c,&fm,x+42.,y+47.,15,accent(),MODES[k].0);
    let verdict=if k==DUEL {
        if let Some(other)=&app.hall.remote {
            match sc.points.cmp(&other.points).then_with(||sc.accuracy().total_cmp(&other.accuracy())){
                std::cmp::Ordering::Greater=>"ПОБЕДА",std::cmp::Ordering::Less=>"СОПЕРНИК БЫСТРЕЕ",_=>"НИЧЬЯ"
            }
        }else if app.hall.aborted{"СОПЕРНИК ВЫШЕЛ"}else{"ЖДЁМ СОПЕРНИКА"}
    }else if matches!(k,BOSS|SPEED)&&!sc.cleared {"ЦЕЛЬ НЕ ДОСТИГНУТА"}
    else if app.hall.pb{"ЛИЧНЫЙ РЕКОРД"}else if sc.cleared {"ИСПЫТАНИЕ ПРОЙДЕНО"}else{"ИТОГ ПОПЫТКИ"};
    text_l(c,&app.f_title,x+42.,y+111.,43,text_col(),verdict);
    text_r(c,&fm,x+1070.,y+95.,28,accent(),&time_label(sc.elapsed_ms));
    let values=[("ОЧКИ",sc.points.to_string()),("ТОЧНОСТЬ",format!("{:.1}%",sc.accuracy())),("ПОПАДАНИЯ",sc.hits.to_string()),
        ("ПРОМАХИ",sc.misses.to_string()),("ПЕРВЫЙ ХИТ",reaction(sc)),("СЕРИЯ",sc.best_chain.to_string())];
    for (i,(label,value)) in values.iter().enumerate(){
        let px=x+42.+i as f32*174.;
        c.draw_rect(rect(px,y+149.,162.,93.),rgb(0.054,0.086,0.15));
        text_l(c,&fm,px+14.,y+176.,13,muted(),label);
        caption(c,&fh,rect(px+14.,y+187.,134.,42.),25,text_col(),value);
    }
    text_l(c,&fm,x+42.,y+292.,14,accent(),"ДИНАМИКА   /   ДО 10 ПОПЫТОК");
    text_r(c,&fm,x+1070.,y+292.,14,green(),&format!("РЕКОРД: {}",best(app,&r.key)));
    if let Some(h)=app.profile.hall.find(&r.key){
        let top=h.recent.iter().map(|s|s.points).max().unwrap_or(1).max(1);
        for (i,rec) in h.recent.iter().enumerate(){
            let height=96.*rec.points as f32/top as f32;
            let px=x+42.+i as f32*104.;
            c.draw_rect(rect(px,y+439.-height,86.,height+2.),if i+1==h.recent.len(){accent()}else{accent2()});
            text_c(c,&fm,px+43.,y+421.-height,13,text_col(),&rec.points.to_string());
        }
    }
    if let Some(other)=&app.hall.remote {
        text_l(c,&fh,x+42.,y+490.,19,gold(),&format!("СОПЕРНИК    {} очков   ·   {:.1}%   ·   {}",other.points,other.accuracy(),reaction(other)));
    }else if k==SPEED {
        text_l(c,&fh,x+42.,y+490.,19,gold(),&format!("Поражено {} из {} целей",sc.hits,r.key.spec.goal));
    }
    let badges=BADGES.iter().enumerate().filter(|(i,_)|app.hall.earned&(1<<i)!=0).map(|(_,n)|*n).collect::<Vec<_>>().join("   •   ");
    caption(c,&fh,rect(x+42.,y+508.,1030.,48.),19,green(),&if badges.is_empty(){"".into()}else{format!("НОВЫЕ ЗНАЧКИ   /   {badges}")});
    button(app,c,rect(x+42.,y+586.,500.,60.),if app.in_online{"В МЕНЮ"}else{"В ЗАЛ"},H(Cmd::Back),Btn::Secondary);
    if !app.in_online {button(app,c,rect(x+572.,y+586.,500.,60.),"ЕЩЁ РАЗ   /   ENTER",H(Cmd::Again),Btn::Primary);}
}
