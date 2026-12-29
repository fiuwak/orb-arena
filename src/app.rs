use crate::audio::AudioKit;
use crate::drills::{Cmd,Hall};
mod hall;
use crate::map::{MapDef, MapId, ARENA_HALF, PLAYER_RADIUS};
use crate::net::{
    list_local_ips, C2S, ClientEvent, ClientNet, HostEvent, HostNet, LobbyPlayer, PlayerBrief,
    PlayerSnap, S2C,
};
use crate::save::{self, sanitize_name, Profile, RecordEntry};
use crate::sim::{
    clamp_unlim_size, clamp_unlim_speed, damage_for, make_results, mark_dead, pick_respawn,
    pick_spawn_points, raycast_enemies, raycast_players, spawn_enemies_tuned, update_enemies, Enemy,
    Mode, PlayerState, PlayerStats, ResultRow, Rng, MAX_HP, PVP_INVULN, PVP_RESPAWN_DELAY,
    UNLIM_SIZES, UNLIM_SPEEDS,
};
use crate::world::World;
use crate::weapon::{Control as WeaponControl, Weapon};
use godot::classes::input::MouseMode;
use godot::classes::{
    Control, DisplayServer, Font, FontFile, Input, InputEvent, InputEventKey, InputEventMouseButton,
    InputEventMouseMotion,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TAG_TEXT: u8 = 0;
pub const TAG_GOLD: u8 = 1;
pub const TAG_RED: u8 = 2;
pub const TAG_MUTED: u8 = 3;
pub const TAG_CYAN: u8 = 4;
pub const TAG_GREEN: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Hall,
    Drill,
    Report,
    Main,
    Solo,
    HostSetup,
    JoinSetup,
    Lobby,
    Settings,
    Records,
    Playing,
    Results,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Name,
    Ip,
    Port,
    Chat,
    Cm,
    Dpi,
    Fov,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    Hall(Cmd),
    GotoMain,
    GotoSolo,
    GotoHostSetup,
    GotoJoinSetup,
    GotoSettings,
    GotoRecords,
    Quit,
    SelectMode(Mode),
    SelectMap(MapId),
    SelectDuration(u16),
    SelectUnlimSpeed(usize),
    SelectUnlimSize(usize),
    StartSolo,
    CreateLobby,
    JoinLobby,
    Focus(Focus),
    LobbyReadyToggle,
    HostStart,
    LeaveLobby,
    SelectCrosshair(usize),
    SelectScale(f32),
    ToggleFps,
    SaveSettings,
    SettingsBack,
    Resume,
    Weapon(WeaponControl),
    RestartSolo,
    FinishSolo,
    PauseLeave,
    ResultsAgain,
    ResultsToLobby,
    ResultsLeave,
    CopyIp(String),
    SendChat,
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub rect: Rect2,
    pub action: UiAction,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub kind: u8,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct ChatLine {
    pub from: String,
    pub text: String,
    pub system: bool,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct Popup {
    pub world: Vector3,
    pub text: String,
    pub tag: u8,
    pub off: Vector2,
    pub t: f32,
    pub life: f32,
    pub big: bool,
}

#[derive(Clone, Debug)]
pub struct FeedItem {
    pub text: String,
    pub tag: u8,
    pub t: f32,
}

pub struct Game {
    pub modified_rules:bool,
    pub mode: Mode,
    pub duration: u16,
    pub time_left: f32,
    pub pre_t: f32,
    pub enemies: Vec<Enemy>,
    pub players: BTreeMap<u32, PlayerState>,
    pub rng: Rng,
    pub paused: bool,
    pub weapon: Weapon,
    pub snap_t: f32,
    pub state_t: f32,
    pub hitmarker_t: f32,
    pub hitmarker_head: bool,
    pub killmark_t: f32,
    pub streak_val: u32,
    pub streak_t: f32,
    pub popups: Vec<Popup>,
    pub feed: Vec<FeedItem>,
    pub elapsed: f32,
    pub shot_pulse: f32,
}

fn now_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678)
}

pub fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.001 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.2}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn parse_num(s: &str) -> Option<f32> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    t.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn clean_chat(s: &str) -> String {
    let out: String = s.chars().filter(|c| !c.is_control()).take(140).collect();
    out.trim().to_string()
}

/// Yaw that makes a freshly spawned player look toward the arena center.
fn spawn_yaw(pos: Vector3) -> f32 {
    pos.x.atan2(pos.z)
}

fn load_font(path: &str) -> Gd<Font> {
    let mut f = FontFile::new_gd();
    let _ = f.load_dynamic_font(path);
    f.upcast()
}

fn push_popup(
    g: &mut Game,
    world: Vector3,
    text: String,
    tag: u8,
    big: bool,
    off: Vector2,
    life: f32,
) {
    if g.popups.len() > 28 {
        g.popups.remove(0);
    }
    g.popups.push(Popup { world, text, tag, off, t: 0.0, life, big });
}

pub struct App {
    pub hall:Hall,
    // Fonts
    pub f_title: Gd<Font>,
    pub f_head: Gd<Font>,
    pub f_body: Gd<Font>,
    pub f_mono: Gd<Font>,
    // Core
    pub world: World,
    pub audio: AudioKit,
    pub map: MapDef,
    pub map_id: MapId,
    pub profile: Profile,
    // UI
    pub screen: Screen,
    pub mouse_pos: Vector2,
    pub zones: Vec<Zone>,
    pub toast: Option<Toast>,
    pub time: f32,
    pub fps: f32,
    pub quit_requested: bool,
    // Text editing
    pub focus: Option<Focus>,
    pub name_buf: String,
    pub ip_buf: String,
    pub port_buf: String,
    pub cm_buf: String,
    pub dpi_buf: String,
    pub fov_buf: String,
    pub chat_buf: String,
    // Setup selections
    pub mode: Mode,
    pub duration: u16,
    pub settings_back: Screen,
    // Net
    pub host: Option<HostNet>,
    pub client: Option<ClientNet>,
    pub my_id: u32,
    pub is_host: bool,
    pub in_online: bool,
    pub lobby_players: Vec<LobbyPlayer>,
    pub lobby_duration: u16,
    pub lobby_map: MapId,
    pub host_name: String,
    pub connecting: bool,
    pub connect_t: f32,
    pub connect_addr: String,
    pub chat_log: Vec<ChatLine>,
    pub countdown: Option<f32>,
    pub countdown_announced: i32,
    pub pending_conns: HashSet<u32>,
    pub local_ips: Vec<(String, String)>,
    // Match
    pub game: Option<Game>,
    /// Left mouse button currently held while playing (tracked from input events).
    pub fire_held: bool,
    pub aim: crate::weapon::Aim,
    fire_tap: bool,
    pub recoil_tab: bool,
    jump_buffer: f32,
    /// Space was held on the previous frame (for edge-triggered jumps).
    pub jump_down: bool,
    // Results
    pub results: Vec<ResultRow>,
    pub results_mode: Mode,
    pub results_duration: u16,
    pub results_map: MapId,
    pub results_online: bool,
}

impl App {
    pub fn new(base: &mut Gd<Control>) -> Self {
        let profile = save::load_profile();
        let map_id = MapId::from_id(profile.map);
        let map = MapDef::from_id(map_id);
        let world = World::new(base, &map);
        let audio = AudioKit::new();
        audio.attach(base);
        let f_title = load_font("res://assets/fonts/RussoOne-Regular.ttf");
        let f_head = load_font("res://assets/fonts/Play-Bold.ttf");
        let f_body = load_font("res://assets/fonts/Play-Regular.ttf");
        let f_mono = load_font("res://assets/fonts/JetBrainsMono-SemiBold.ttf");
        let name_buf = profile.name.clone();
        let cm_buf = fmt_num(profile.cm360);
        let dpi_buf = fmt_num(profile.dpi);
        let fov_buf = fmt_num(profile.fov);
        let mut local_ips = list_local_ips();
        if local_ips.is_empty() {
            local_ips.push(("127.0.0.1".to_string(), "локальный".to_string()));
        }
        Self {
            hall: Hall::default(),
            f_title,
            f_head,
            f_body,
            f_mono,
            world,
            audio,
            map,
            map_id,
            profile,
            screen: Screen::Main,
            mouse_pos: Vector2::new(0.0, 0.0),
            zones: Vec::new(),
            toast: None,
            time: 0.0,
            fps: 60.0,
            quit_requested: false,
            focus: None,
            name_buf,
            ip_buf: String::new(),
            port_buf: "25565".to_string(),
            cm_buf,
            dpi_buf,
            fov_buf,
            chat_buf: String::new(),
            mode: Mode::Arena,
            duration: 60,
            settings_back: Screen::Main,
            host: None,
            client: None,
            my_id: 0,
            is_host: false,
            in_online: false,
            fire_held: false,
            aim: Default::default(),
            fire_tap: false,
            recoil_tab: false,
            jump_buffer: 0.0,
            jump_down: false,
            lobby_players: Vec::new(),
            lobby_duration: 60,
            lobby_map: map_id,
            host_name: String::new(),
            connecting: false,
            connect_t: 0.0,
            connect_addr: String::new(),
            chat_log: Vec::new(),
            countdown: None,
            countdown_announced: 0,
            pending_conns: HashSet::new(),
            local_ips,
            game: None,
            results: Vec::new(),
            results_mode: Mode::Arena,
            results_duration: 60,
            results_map: map_id,
            results_online: false,
        }
    }

    // ------------------------------------------------------------------ helpers

    pub fn set_toast(&mut self, text: &str, kind: u8) {
        self.toast = Some(Toast { text: text.to_string(), kind, t: 0.0 });
    }

    fn capture_mouse(&mut self) {
        self.aim=Default::default();
        self.zones.clear();
        self.fire_tap = false;
        self.jump_buffer = 0.0;
        self.fire_held = false;
        self.jump_down = false;
        Input::singleton().set_mouse_mode(MouseMode::CAPTURED);
    }

    fn end_burst(&mut self) {
        if let Some(run)=self.hall.run.as_mut(){run.release();}
        if let Some(g) = self.game.as_mut() {
            if let Some(me) = g.players.get_mut(&self.my_id) {
                g.weapon.release(&mut me.yaw, &mut me.pitch);
            }
        }
    }

    fn release_mouse(&mut self) {
        self.aim=Default::default();
        self.end_burst();
        self.zones.clear();
        self.fire_tap = false;
        self.jump_buffer = 0.0;
        self.fire_held = false;
        self.jump_down = false;
        Input::singleton().set_mouse_mode(MouseMode::VISIBLE);
    }

    /// Makes `id` the active map, rebuilding the 3D world. Does not touch preferences.
    pub fn ensure_active_map(&mut self, id: MapId) {
        if self.map_id == id && self.map.id == id && self.world.active_map == id {
            return;
        }
        self.map_id = id;
        self.map = MapDef::from_id(id);
        self.world.apply_map(&self.map);
    }

    /// Menu map picker: activates the map and remembers it in the profile.
    fn select_map(&mut self, id: MapId) {
        self.profile.map = id.id();
        save::save_profile(&self.profile);
        self.ensure_active_map(id);
        self.audio.play("click", -6.0, 1.0);
    }

    pub fn buf_ref(&self, f: Focus) -> &str {
        match f {
            Focus::Name => &self.name_buf,
            Focus::Ip => &self.ip_buf,
            Focus::Port => &self.port_buf,
            Focus::Chat => &self.chat_buf,
            Focus::Cm => &self.cm_buf,
            Focus::Dpi => &self.dpi_buf,
            Focus::Fov => &self.fov_buf,
        }
    }

    fn buf_mut(&mut self, f: Focus) -> &mut String {
        match f {
            Focus::Name => &mut self.name_buf,
            Focus::Ip => &mut self.ip_buf,
            Focus::Port => &mut self.port_buf,
            Focus::Chat => &mut self.chat_buf,
            Focus::Cm => &mut self.cm_buf,
            Focus::Dpi => &mut self.dpi_buf,
            Focus::Fov => &mut self.fov_buf,
        }
    }

    pub fn commit_focus(&mut self) {
        let Some(f) = self.focus.take() else { return };
        match f {
            Focus::Name => {
                self.profile.name = sanitize_name(&self.name_buf);
                self.name_buf = self.profile.name.clone();
            }
            Focus::Ip => {
                self.ip_buf = self.ip_buf.trim().to_string();
            }
            Focus::Port => {
                let clean: String = self.port_buf.chars().filter(|c| c.is_ascii_digit()).take(5).collect();
                let p = clean.parse::<u16>().ok().filter(|p| *p >= 1).unwrap_or(25565);
                self.port_buf = p.to_string();
            }
            Focus::Chat => {
                self.chat_buf.clear();
            }
            Focus::Cm => {
                if let Some(v) = parse_num(&self.cm_buf) {
                    self.profile.cm360 = v.clamp(5.0, 120.0);
                }
                self.cm_buf = fmt_num(self.profile.cm360);
            }
            Focus::Dpi => {
                if let Some(v) = parse_num(&self.dpi_buf) {
                    self.profile.dpi = v.clamp(100.0, 6400.0);
                }
                self.dpi_buf = fmt_num(self.profile.dpi);
            }
            Focus::Fov => {
                if let Some(v) = parse_num(&self.fov_buf) {
                    self.profile.fov = v.clamp(60.0, 120.0);
                }
                self.fov_buf = fmt_num(self.profile.fov);
            }
        }
    }

    pub fn goto(&mut self, screen: Screen) {
        self.commit_focus();
        self.zones.clear();
        self.focus = None;
        self.screen = screen;
        match screen {
            Screen::HostSetup => {
                self.name_buf = self.profile.name.clone();
                let mut ips = list_local_ips();
                if ips.is_empty() {
                    ips.push(("127.0.0.1".to_string(), "локальный".to_string()));
                }
                self.local_ips = ips;
            }
            Screen::JoinSetup => {
                self.name_buf = self.profile.name.clone();
            }
            Screen::Settings => {
                self.name_buf = self.profile.name.clone();
                self.cm_buf = fmt_num(self.profile.cm360);
                self.dpi_buf = fmt_num(self.profile.dpi);
                self.fov_buf = fmt_num(self.profile.fov);
            }
            _ => {}
        }
    }

    fn rules(&self,mode:Mode)->String{
        let p=&self.profile;
        format!("1.5.1/{:?}/{}/{}/{}/{:?}",p.weapon,p.cm360,p.dpi,p.fov,
            if mode.endless(){(p.unlim_speed,p.unlim_size)}else{(0,0)})
    }

    pub fn arena_best(&self, mode: Mode, duration: u16) -> Option<&RecordEntry> {
        let key = mode.key();
        let dur = if mode.endless() { 0 } else { duration };
        let rules=self.rules(mode);
        self.profile
            .records
            .iter()
            .filter(|r| r.mode == key && r.duration == dur && !r.online && r.map==self.map_id.id() && r.rules==rules)
            .max_by_key(|r|r.score)
    }
    pub fn best_for_mode(&self, mode:Mode, duration:u16)->Option<i32>{
        self.arena_best(mode,duration).map(|r|r.score)
    }

    // ------------------------------------------------------------------ actions

    pub fn handle_action(&mut self, act: UiAction) {
        match act {
            UiAction::Hall(cmd)=>self.hall_action(cmd),
            UiAction::GotoMain => {
                self.audio.play("click", -6.0, 1.0);
                if self.in_online || self.game.is_some() {
                    self.leave_to_main(None);
                } else {
                    self.goto(Screen::Main);
                }
            }
            UiAction::GotoSolo => {
                self.audio.play("click", -6.0, 1.0);
                self.goto(Screen::Solo);
            }
            UiAction::GotoHostSetup => {
                self.hall.duel_host=false;
                self.audio.play("click", -6.0, 1.0);
                self.goto(Screen::HostSetup);
            }
            UiAction::GotoJoinSetup => {
                self.audio.play("click", -6.0, 1.0);
                self.goto(Screen::JoinSetup);
            }
            UiAction::GotoSettings => {
                self.audio.play("click", -6.0, 1.0);
                self.settings_back = Screen::Main;
                self.goto(Screen::Settings);
            }
            UiAction::GotoRecords => {
                self.audio.play("click", -6.0, 1.0);
                self.goto(Screen::Records);
            }
            UiAction::Quit => {
                self.quit_requested = true;
            }
            UiAction::SelectMode(m) => {
                self.mode = m;
                self.audio.play("click", -6.0, 1.0);
            }
            UiAction::SelectMap(m) => {
                self.select_map(m);
            }
            UiAction::SelectDuration(d) => {
                self.duration = d;
                self.audio.play("click", -6.0, 1.0);
            }
            UiAction::SelectUnlimSpeed(i) => {
                self.profile.unlim_speed = clamp_unlim_speed(i);
                save::save_profile(&self.profile);
                self.audio.play("click", -8.0, 1.1);
            }
            UiAction::SelectUnlimSize(i) => {
                self.profile.unlim_size = clamp_unlim_size(i);
                save::save_profile(&self.profile);
                self.audio.play("click", -8.0, 1.1);
            }
            UiAction::StartSolo => {
                self.commit_focus();
                self.audio.play("click", -6.0, 1.0);
                self.start_solo(self.mode, self.duration);
            }
            UiAction::CreateLobby => {
                self.create_lobby();
            }
            UiAction::JoinLobby => {
                self.join_lobby();
            }
            UiAction::Focus(f) => {
                if self.focus == Some(f) {
                    return;
                }
                self.commit_focus();
                if matches!(f, Focus::Chat | Focus::Cm | Focus::Dpi | Focus::Fov) {
                    self.buf_mut(f).clear();
                }
                self.focus = Some(f);
                self.audio.play("click", -12.0, 1.3);
            }
            UiAction::LobbyReadyToggle => self.toggle_ready(),
            UiAction::HostStart => self.host_start_match(),
            UiAction::LeaveLobby => self.leave_lobby(),
            UiAction::SelectCrosshair(i) => {
                self.profile.crosshair = i;
                self.audio.play("click", -8.0, 1.1);
            }
            UiAction::SelectScale(s) => {
                self.profile.crosshair_scale = s.clamp(0.6, 2.0);
                self.audio.play("click", -8.0, 1.1);
            }
            UiAction::ToggleFps => {
                self.profile.show_fps = !self.profile.show_fps;
                self.audio.play("click", -8.0, 1.1);
            }
            UiAction::SaveSettings => {
                if self.save_settings() { self.set_toast("Настройки сохранены", 2); }
                self.audio.play("click", -4.0, 1.0);
            }
            UiAction::SettingsBack => {
                self.save_settings();
                let back = self.settings_back;
                self.audio.play("click", -6.0, 1.0);
                self.goto(back);
            }
            UiAction::Resume => self.toggle_pause(),
            UiAction::Weapon(action) => {
                if !self.game.as_ref().is_some_and(|g|g.paused) && self.screen!=Screen::Hall {return;}
                if let WeaponControl::Tab(tab) = action {
                    self.recoil_tab = tab;
                } else {
                    let old = self.profile.weapon;
                    self.profile.weapon.edit(self.recoil_tab, action);
                    if self.profile.weapon == old { return; }
                    if let Some(g)=self.game.as_mut(){
                        g.modified_rules=true;
                        if self.recoil_tab { g.weapon.kick = Default::default(); }
                    }
                    if !save::save_profile(&self.profile) {
                        self.set_toast("Не удалось записать профиль на диск", 1);
                    }
                }
                self.zones.clear();
                self.audio.play("click", -10.0, 1.15);
            }
            UiAction::RestartSolo => {
                if let Some(g) = &self.game {
                    let (m, d, map) = (g.mode, g.duration, self.map_id);
                    self.ensure_active_map(map);
                    self.start_solo(m, d);
                }
            }
            UiAction::FinishSolo => {
                // Ends an endless solo match from the pause menu and saves the record.
                if let Some(g) = self.game.take() {
                    if !self.in_online && g.mode.endless() {
                        self.finish_match(&g, false);
                    } else {
                        self.game = Some(g);
                    }
                }
            }
            UiAction::PauseLeave => {
                self.leave_to_main(None);
            }
            UiAction::ResultsAgain => {
                self.audio.play("click", -6.0, 1.0);
                let (m, d, map) = (self.results_mode, self.results_duration, self.results_map);
                self.ensure_active_map(map);
                self.start_solo(m, d);
            }
            UiAction::ResultsToLobby => {
                if self.is_host && self.host.is_some() {
                    self.audio.play("click", -6.0, 1.0);
                    self.return_to_lobby_host();
                }
            }
            UiAction::ResultsLeave => {
                self.audio.play("click", -6.0, 1.0);
                self.leave_to_main(None);
            }
            UiAction::SendChat => {
                self.send_chat();
                self.focus = Some(Focus::Chat);
            }
            UiAction::CopyIp(ip) => {
                DisplayServer::singleton().clipboard_set(&ip);
                self.set_toast(&format!("Скопировано: {}", ip), 2);
                self.audio.play("click", -8.0, 1.2);
            }
        }
    }

    fn save_settings(&mut self) -> bool {
        self.commit_focus();
        self.profile.map = self.map_id.id();
        self.profile.sanitize();
        let saved = save::save_profile(&self.profile);
        if !saved { self.set_toast("Не удалось записать профиль на диск", 1); }
        self.name_buf = self.profile.name.clone();
        self.cm_buf = fmt_num(self.profile.cm360);
        self.dpi_buf = fmt_num(self.profile.dpi);
        self.fov_buf = fmt_num(self.profile.fov);
        saved
    }

    fn leave_to_main(&mut self, toast: Option<(&str, u8)>) {
        self.cleanup_online();
        self.cleanup_match();
        self.focus = None;
        self.countdown = None;
        self.connecting = false;
        self.chat_buf.clear();
        self.release_mouse();
        self.screen = Screen::Main;
        if let Some((text, kind)) = toast {
            self.set_toast(text, kind);
        }
    }

    fn cleanup_online(&mut self) {
        self.hall.duel_host=false;
        if let Some(h) = self.host.take() {
            h.shutdown();
        }
        if let Some(c) = self.client.take() {
            c.close();
        }
        self.in_online = false;
        self.is_host = false;
        self.my_id = 0;
        self.lobby_players.clear();
        self.pending_conns.clear();
        self.chat_log.clear();
        self.host_name.clear();
        self.connecting = false;
    }

    fn cleanup_match(&mut self) {
        if let Some(scene)=self.hall.scene.take(){scene.close(&mut self.world);}
        self.hall.run=None;
        self.world.root.set_visible(true);
        self.game = None;
        self.world.clear_dynamic();
        self.release_mouse();
    }

    // ------------------------------------------------------------------ lobby / networking

    fn broadcast_lobby(&self) {
        if let Some(h) = &self.host {
            h.broadcast(&S2C::Lobby {
                duel:self.hall.duel_host,
                players: self.lobby_players.clone(),
                duration: self.lobby_duration,
                map: self.lobby_map.id(),
                in_game: self.screen != Screen::Lobby,
            });
        }
    }

    fn push_chat_system(&mut self, text: &str) {
        if self.chat_log.len() >= 100 { self.chat_log.drain(..20); }
        self.chat_log.push(ChatLine { from: String::new(), text: text.to_string(), system: true, t: 0.0 });
        if let Some(h) = &self.host {
            h.broadcast(&S2C::Chat { from: String::new(), text: text.to_string(), system: true });
        }
    }

    fn create_lobby(&mut self) {
        self.commit_focus();
        let port: u16 = match self.port_buf.trim().parse::<u16>() {
            Ok(p) if p >= 1 => p,
            _ => {
                self.set_toast("Некорректный порт (1–65535)", 1);
                self.audio.play("deny", -4.0, 1.0);
                return;
            }
        };
        match HostNet::start(port) {
            Ok(net) => {
                self.host = Some(net);
                self.client = None;
                self.in_online = true;
                self.is_host = true;
                self.my_id = 0;
                self.lobby_duration = if self.hall.duel_host {25}else{self.duration};
                self.lobby_map = self.map_id;
                self.ensure_active_map(self.lobby_map);
                self.lobby_players = vec![LobbyPlayer {
                    id: 0,
                    name: self.profile.name.clone(),
                    ready: true,
                    is_host: true,
                }];
                self.pending_conns.clear();
                self.chat_log.clear();
                self.chat_log.push(ChatLine {
                    from: String::new(),
                    text: format!(
                        "Лобби создано: PVP-матч без ботов, карта {}, {} сек. Друзья подключаются по вашему IP Radmin VPN (порт {}).",
                        self.lobby_map.name(),
                        self.duration,
                        port
                    ),
                    system: true,
                    t: 0.0,
                });
                self.countdown = None;
                self.port_buf = port.to_string();
                if self.hall.duel_host {
                    self.chat_log[0].text=format!("Дуэль реакций • 2 игрока • 10 сигналов. Порт {port}. Оба игрока получают одинаковые цели.");
                }
                self.focus = None;
                self.screen = Screen::Lobby;
                self.audio.play("click", -4.0, 1.0);
            }
            Err(e) => {
                self.set_toast(&e, 1);
                self.audio.play("deny", -4.0, 1.0);
            }
        }
    }

    fn join_lobby(&mut self) {
        if self.connecting {
            return;
        }
        self.commit_focus();
        let ip = self.ip_buf.trim().to_string();
        if ip.is_empty() {
            self.set_toast("Введите IP-адрес хоста в Radmin VPN", 1);
            self.audio.play("deny", -4.0, 1.0);
            return;
        }
        let port: u16 = match self.port_buf.trim().parse::<u16>() {
            Ok(p) if p >= 1 => p,
            _ => {
                self.set_toast("Некорректный порт (1–65535)", 1);
                self.audio.play("deny", -4.0, 1.0);
                return;
            }
        };
        let addr = format!("{}:{}", ip, port);
        if let Some(c) = self.client.take() {
            c.close();
        }
        self.client = Some(ClientNet::connect_async(addr.clone()));
        self.connecting = true;
        self.connect_t = 0.0;
        self.connect_addr = addr;
        self.ip_buf = ip;
        self.port_buf = port.to_string();
        self.focus = None;
        self.audio.play("click", -6.0, 1.0);
    }

    fn leave_lobby(&mut self) {
        if self.is_host {
            self.leave_to_main(None);
        } else {
            self.leave_to_main(Some(("Вы покинули лобби", 0)));
        }
    }

    fn toggle_ready(&mut self) {
        if self.is_host || !self.in_online {
            return;
        }
        let cur = self.lobby_players.iter().find(|p| p.id == self.my_id).map(|p| p.ready).unwrap_or(false);
        let new = !cur;
        if let Some(c) = &self.client {
            c.send(&C2S::Ready { ready: new });
        }
        if let Some(p) = self.lobby_players.iter_mut().find(|p| p.id == self.my_id) {
            p.ready = new;
        }
        self.audio.play("click", -4.0, if new { 1.2 } else { 0.9 });
    }

    fn host_start_match(&mut self) {
        if self.host.is_none() || self.countdown.is_some() || self.screen != Screen::Lobby {
            return;
        }
        if self.hall.duel_host && self.lobby_players.len()!=2 {
            self.set_toast("Дождитесь второго игрока",1);
            return;
        }
        self.commit_focus();
        let not_ready = self.lobby_players.iter().filter(|p| !p.is_host && !p.ready).count();
        if not_ready > 0 {
            self.set_toast("Не все игроки готовы", 1);
            self.audio.play("deny", -4.0, 1.0);
            return;
        }
        self.countdown = Some(3.0);
        self.countdown_announced = 3;
        self.focus = None;
        if let Some(h) = &self.host {
            h.broadcast(&S2C::Countdown { secs: 3 });
        }
        self.audio.play("beep", -2.0, 1.0);
    }

    fn update_host_countdown(&mut self, dt: f32) {
        if self.host.is_none() {
            return;
        }
        let Some(mut c) = self.countdown else { return };
        if self.screen != Screen::Lobby {
            self.countdown = None;
            return;
        }
        c -= dt;
        let cur = c.ceil() as i32;
        if cur != self.countdown_announced && cur >= 1 && cur <= 3 {
            self.countdown_announced = cur;
            if let Some(h) = &self.host {
                h.broadcast(&S2C::Countdown { secs: cur as u8 });
            }
            self.audio.play("beep", -2.0, 1.0);
        }
        if c <= 0.0 {
            self.countdown = None;
            self.begin_match_host();
        } else {
            self.countdown = Some(c);
        }
    }

    fn send_chat(&mut self) {
        let text = clean_chat(&self.chat_buf);
        self.chat_buf.clear();
        if text.is_empty() {
            return;
        }
        if self.is_host {
            let from = self.profile.name.clone();
            if self.chat_log.len() >= 100 { self.chat_log.drain(..20); }
            self.chat_log.push(ChatLine { from: from.clone(), text: text.clone(), system: false, t: 0.0 });
            if let Some(h) = &self.host {
                h.broadcast(&S2C::Chat { from, text, system: false });
            }
        } else if let Some(c) = &self.client {
            c.send(&C2S::Chat { text });
        }
    }

    fn poll_net(&mut self) {
        for _ in 0..256 {
            let ev = match self.host.as_ref() {
                Some(h) => match h.events.try_recv() {
                    Ok(e) => e,
                    Err(_) => break,
                },
                None => break,
            };
            match ev {
                HostEvent::Connected(id) => {
                    self.pending_conns.insert(id);
                }
                HostEvent::Disconnected(id) => self.on_host_player_left(id),
                HostEvent::Msg(id, msg) => self.on_client_msg(id, msg),
                HostEvent::Stopped => {}
            }
        }
        for _ in 0..128 {
            let ev = match self.client.as_ref() {
                Some(c) => match c.events.try_recv() {
                    Ok(e) => e,
                    Err(_) => break,
                },
                None => break,
            };
            match ev {
                ClientEvent::Connected => {
                    if let Some(c) = &self.client {
                        let name = sanitize_name(&self.name_buf);
                        c.send(&C2S::Hello { name, protocol: crate::net::PROTOCOL });
                    }
                }
                ClientEvent::Msg(msg) => self.on_server_msg(msg),
                ClientEvent::Disconnected(reason) => self.on_client_disconnected(reason),
            }
            if self.client.is_none() {
                break;
            }
        }
    }

    fn on_host_player_left(&mut self, id: u32) {
        self.pending_conns.remove(&id);
        let found = self.lobby_players.iter().find(|p| p.id == id).cloned();
        let Some(pl) = found else {
            // May still be in the game roster
            if let Some(mut g) = self.game.take() {
                g.players.remove(&id);
                self.game = Some(g);
            }
            return;
        };
        if pl.is_host {
            return;
        }
        if self.hall.duel_host {
            self.countdown=None;
            if matches!(self.screen,Screen::Drill|Screen::Report) {
                self.hall.aborted=self.hall.remote.is_none();
                self.lobby_players.retain(|p|p.id!=id);
                return;
            }
        }
        match self.screen {
            Screen::Lobby => {
                self.lobby_players.retain(|p| p.id != id);
                let text = format!("{} отключился", pl.name);
                self.push_chat_system(&text);
                self.broadcast_lobby();
            }
            Screen::Playing => {
                self.lobby_players.retain(|p| p.id != id);
                if let Some(mut g) = self.game.take() {
                    g.players.remove(&id);
                    if g.feed.len() > 6 {
                        g.feed.remove(0);
                    }
                    g.feed.push(FeedItem { text: format!("{} отключился", pl.name), tag: TAG_RED, t: 0.0 });
                    self.game = Some(g);
                }
            }
            _ => {
                self.lobby_players.retain(|p| p.id != id);
            }
        }
    }

    fn on_client_msg(&mut self, id: u32, msg: C2S) {
        match msg {
            C2S::DuelDone {score}=>{
                if self.hall.duel_host && self.lobby_players.iter().any(|p|p.id==id) {
                    self.accept_duel_score(score);
                }
            }
            C2S::Hello { name, protocol } => {
                if protocol != crate::net::PROTOCOL {
                    if let Some(h) = &self.host { h.kick(id, "Требуется одинаковая версия ORB ARENA"); }
                    return;
                }
                if self.screen != Screen::Lobby || self.countdown.is_some() {
                    if let Some(h) = &self.host {
                        h.send_to(id, &S2C::Reject { reason: "Идёт матч, попробуйте позже".into() });
                        h.kick(id, "Идёт матч");
                    }
                    return;
                }
                if self.lobby_players.len() >= if self.hall.duel_host {2}else{17} {
                    if let Some(h) = &self.host {
                        h.send_to(id, &S2C::Reject { reason: "Лобби заполнено".into() });
                        h.kick(id, "Лобби заполнено");
                    }
                    return;
                }
                if self.lobby_players.iter().any(|p| p.id == id) {
                    return;
                }
                let name = sanitize_name(&name);
                self.lobby_players.push(LobbyPlayer { id, name: name.clone(), ready: false, is_host: false });
                self.lobby_players.sort_by_key(|p| p.id);
                self.pending_conns.remove(&id);
                if let Some(h) = &self.host {
                    h.send_to(
                        id,
                        &S2C::Welcome {
                            id,
                            protocol: crate::net::PROTOCOL,
                            host_name: self.profile.name.clone(),
                            duration: self.lobby_duration,
                            map: self.lobby_map.id(),
                        },
                    );
                }
                let text = format!("{} присоединился к лобби", name);
                self.push_chat_system(&text);
                self.broadcast_lobby();
                self.audio.play("beep", -6.0, 1.25);
            }
            C2S::Chat { text } => {
                if let Some(p) = self.lobby_players.iter().find(|p| p.id == id) {
                    let text = clean_chat(&text);
                    if text.is_empty() {
                        return;
                    }
                    let from = p.name.clone();
                    self.chat_log.push(ChatLine { from: from.clone(), text: text.clone(), system: false, t: 0.0 });
                    if self.chat_log.len() > 100 {
                        self.chat_log.drain(..20);
                    }
                    if let Some(h) = &self.host {
                        h.broadcast(&S2C::Chat { from, text, system: false });
                    }
                    if self.screen == Screen::Lobby {
                        self.audio.play("click", -16.0, 1.4);
                    }
                }
            }
            C2S::Ready { ready } => {
                if self.screen != Screen::Lobby || self.countdown.is_some() { return; }
                let mut changed = false;
                if let Some(p) = self.lobby_players.iter_mut().find(|p| p.id == id && !p.is_host) {
                    if p.ready != ready {
                        p.ready = ready;
                        changed = true;
                    }
                }
                if changed && self.screen == Screen::Lobby {
                    self.broadcast_lobby();
                }
            }
            C2S::Fire { dir: [x,y,z] } => {
                if !self.is_host || self.screen != Screen::Playing { return; }
                let dir = Vector3::new(x,y,z);
                if !(0.999..=1.001).contains(&dir.length_squared()) { return; }
                let Some(mut g) = self.game.take() else { return };
                let now = g.elapsed;
                if g.pre_t <= 0.0 && g.time_left > 0.0 {
                    if let Some(p) = g.players.get_mut(&id).filter(|p| p.alive && now + 0.048 >= p.next_shot) {
                        // Allow packet jitter, but never bank shots while idle.
                        p.next_shot = p.next_shot.max(now - 0.048) + crate::weapon::INTERVAL;
                        p.stats.record_shot();
                        let eye = p.eye();
                        let dir = dir.normalized();
                        let wall = self.map.raycast(eye,dir,160.0);
                        if let Some(hit) = raycast_players(&g.players,id,eye,dir,wall) {
                            self.apply_hit_player_host(&mut g,id,hit.id,hit.part);
                        }
                    }
                }
                self.game = Some(g);
            }
            C2S::State { x, y, z, yaw, pitch, crouch } => {
                if self.screen == Screen::Playing
                    && x.is_finite()
                    && y.is_finite()
                    && z.is_finite()
                    && yaw.is_finite()
                    && pitch.is_finite()
                {
                    if let Some(mut g) = self.game.take() {
                        let limit = ARENA_HALF - PLAYER_RADIUS - 0.01;
                        let hold = g.players.get(&id).map(|p| p.spawn_hold).unwrap_or(0.0);
                        if let Some(p) = g.players.get_mut(&id) {
                            if p.alive && hold <= 0.0 {
                                // Client-authoritative movement, clamped to the arena and
                                // reasonable vertical bounds (platforms/crates are <= 5.2 m).
                                p.pos = Vector3::new(
                                    x.clamp(-limit, limit),
                                    y.clamp(0.0, 6.5),
                                    z.clamp(-limit, limit),
                                );
                                p.pos = self.map.resolve_circle_at(p.pos, PLAYER_RADIUS, p.pos.y);
                                p.target = p.pos;
                                p.has_target = false;
                            }
                            if p.alive {
                                p.yaw = yaw;
                                p.pitch = pitch.clamp(-1.56, 1.56);
                                p.crouch = crouch;
                            }
                        }
                        self.game = Some(g);
                    }
                }
            }
            C2S::Ping { id: pid } => {
                if let Some(h) = &self.host {
                    h.send_to(id, &S2C::Pong { id: pid });
                }
            }
        }
    }

    fn on_client_disconnected(&mut self, reason: String) {
        if self.hall.duel_host && matches!(self.screen,Screen::Drill|Screen::Report) {
            self.client=None;
            self.hall.aborted=self.hall.remote.is_none();
            return;
        }
        if let Some(c) = self.client.take() {
            c.close();
        }
        let msg = if reason.is_empty() { "Соединение закрыто".to_string() } else { reason };
        self.connecting = false;
        self.in_online = false;
        self.is_host = false;
        self.my_id = 0;
        self.countdown = None;
        self.lobby_players.clear();
        self.chat_log.clear();
        self.focus = None;
        self.cleanup_match();
        self.screen = Screen::Main;
        self.set_toast(&msg, 1);
        self.audio.play("deny", -4.0, 1.0);
    }

    fn on_server_msg(&mut self, msg: S2C) {
        match msg {
            S2C::DuelStart{seed}=>{
                if self.screen==Screen::Lobby && self.hall.duel_host {self.start_drill(seed,true);}
            }
            S2C::DuelDone{score}=>self.accept_duel_score(score),
            S2C::Reject { reason } => self.on_client_disconnected(reason),
            S2C::Closed { reason } => self.on_client_disconnected(reason),
            S2C::Welcome { id, host_name, duration, map, protocol } => {
                if protocol != crate::net::PROTOCOL {
                    self.on_client_disconnected("Требуется одинаковая версия ORB ARENA".into());
                    return;
                }
                self.my_id = id;
                self.host_name = host_name;
                self.lobby_duration = duration;
                self.lobby_map = MapId::from_id(map);
                self.ensure_active_map(self.lobby_map);
                self.connecting = false;
                self.in_online = true;
                self.is_host = false;
                self.lobby_players.clear();
                self.chat_log.clear();
                self.chat_log.push(ChatLine {
                    from: String::new(),
                    text: format!(
                        "Вы подключились к PVP-лобби. Карта: {}. Отметьте готовность и ждите старта!",
                        self.lobby_map.name()
                    ),
                    system: true,
                    t: 0.0,
                });
                self.focus = None;
                self.countdown = None;
                self.screen = Screen::Lobby;
                self.audio.play("beep", -4.0, 1.15);
            }
            S2C::Lobby { players, duration, map, duel, .. } => {
                if self.screen == Screen::Lobby || self.screen == Screen::Results {
                    self.hall.duel_host=duel;
                    self.lobby_players = players;
                    self.lobby_duration = duration;
                    self.lobby_map = MapId::from_id(map);
                    if self.screen == Screen::Lobby {
                        self.ensure_active_map(self.lobby_map);
                    }
                }
            }
            S2C::Chat { from, text, system } => {
                self.chat_log.push(ChatLine { from, text, system, t: 0.0 });
                if self.chat_log.len() > 100 {
                    self.chat_log.drain(..20);
                }
                if self.screen == Screen::Lobby {
                    self.audio.play("click", -16.0, 1.4);
                }
            }
            S2C::Countdown { secs } => {
                if self.screen == Screen::Lobby {
                    self.countdown = Some(secs as f32);
                    self.audio.play("beep", -2.0, 1.0);
                }
            }
            S2C::Start { duration, map, players } => {
                let map_id = MapId::from_id(map);
                self.lobby_map = map_id;
                self.ensure_active_map(map_id);
                self.on_match_start(duration, players);
            }
            S2C::Snapshot { remaining_ms, players } => {
                if self.screen == Screen::Playing {
                    if let Some(mut g) = self.game.take() {
                        self.apply_snapshot(&mut g, remaining_ms, &players);
                        self.game = Some(g);
                    }
                }
            }
            S2C::Hit { by, target, part, dmg, hp, killed, x, y, z } => {
                if self.screen == Screen::Playing {
                    if let Some(mut g) = self.game.take() {
                        self.on_hit_from_host(&mut g, by, target, part, dmg, hp, killed, Vector3::new(x, y, z));
                        self.game = Some(g);
                    }
                }
            }
            S2C::Results { duration, rows } => {
                self.on_results_from_host(duration, rows);
            }
            S2C::ReturnToLobby => {
                self.on_return_to_lobby_client();
            }
            S2C::Pong { .. } => {}
        }
    }

    // ------------------------------------------------------------------ match lifecycle

    pub fn toggle_fullscreen(&mut self) {
        let mut ds = DisplayServer::singleton();
        let cur = ds.window_get_mode();
        let next = if cur == godot::classes::display_server::WindowMode::FULLSCREEN
            || cur == godot::classes::display_server::WindowMode::EXCLUSIVE_FULLSCREEN
        {
            godot::classes::display_server::WindowMode::WINDOWED
        } else {
            godot::classes::display_server::WindowMode::FULLSCREEN
        };
        ds.window_set_mode(next);
        self.audio.play("click", -8.0, 1.0);
    }

    fn start_solo(&mut self, mode: Mode, duration: u16) {
        self.commit_focus();
        self.cleanup_online();
        self.ensure_active_map(self.map_id);
        self.my_id = 0;
        self.is_host = true;
        self.in_online = false;
        // The unlimited mode has no match timer: duration is stored as 0.
        let duration = if mode.endless() { 0 } else { duration };
        let spawn = self.map.player_spawns[0];
        let mut players = BTreeMap::new();
        players.insert(0u32, PlayerState::new(0, &self.profile.name, spawn, spawn_yaw(spawn)));
        let seed = now_seed();
        let mut rng = Rng::new(seed);
        let avoid = vec![spawn];
        let (speed_mul, size_mul) = if mode.endless() {
            (
                UNLIM_SPEEDS[clamp_unlim_speed(self.profile.unlim_speed)],
                UNLIM_SIZES[clamp_unlim_size(self.profile.unlim_size)],
            )
        } else {
            (1.0, 1.0)
        };
        let enemies = spawn_enemies_tuned(mode, &self.map, &mut rng, &avoid, speed_mul, size_mul);
        self.enter_game(mode, duration, enemies, players, rng);
    }

    fn enter_game(
        &mut self,
        mode: Mode,
        duration: u16,
        enemies: Vec<Enemy>,
        players: BTreeMap<u32, PlayerState>,
        rng: Rng,
    ) {
        let duration = if mode.endless() { 0 } else { duration };
        self.world.clear_dynamic();
        self.focus = None;
        self.countdown = None;
        self.chat_buf.clear();
        self.game = Some(Game {
            modified_rules:false,
            mode,
            duration,
            time_left: duration as f32,
            pre_t: 1.4,
            enemies,
            players,
            rng,
            paused: false,
            weapon: Weapon::new(now_seed()),
            snap_t: 0.0,
            state_t: 0.0,
            hitmarker_t: 0.0,
            hitmarker_head: false,
            killmark_t: 0.0,
            streak_val: 0,
            streak_t: 0.0,
            popups: Vec::new(),
            feed: Vec::new(),
            elapsed: 0.0,
            shot_pulse: 0.0,
        });
        self.screen = Screen::Playing;
        self.capture_mouse();
        self.audio.play("beep", -5.0, 0.9);
    }

    fn begin_match_host(&mut self) {
        if self.hall.duel_host {
            if self.lobby_players.len()!=2 {return;}
            let seed=now_seed();
            if let Some(h)=&self.host {h.broadcast(&S2C::DuelStart{seed});}
            self.start_drill(seed,true);
            return;
        }
        let duration = self.lobby_duration;
        self.ensure_active_map(self.lobby_map);
        let mut roster: Vec<(u32, String)> = vec![(0, self.profile.name.clone())];
        let mut clients: Vec<LobbyPlayer> = self.lobby_players.iter().filter(|p| !p.is_host).cloned().collect();
        clients.sort_by_key(|p| p.id);
        for p in clients {
            roster.push((p.id, p.name));
        }
        let spawns = pick_spawn_points(&self.map, roster.len());
        let mut players = BTreeMap::new();
        let mut briefs = Vec::new();
        for (i, (id, name)) in roster.iter().enumerate() {
            let pos = spawns[i];
            players.insert(*id, PlayerState::new(*id, name, pos, spawn_yaw(pos)));
            briefs.push(PlayerBrief { id: *id, name: name.clone() });
        }
        let seed = now_seed();
        let rng = Rng::new(seed);
        if let Some(h) = &self.host {
            h.broadcast(&S2C::Start { duration, map: self.map_id.id(), players: briefs });
        }
        self.my_id = 0;
        self.is_host = true;
        // Online matches are always PvP deathmatch: no bots.
        self.enter_game(Mode::Arena, duration, Vec::new(), players, rng);
    }

    fn on_match_start(&mut self, duration: u16, briefs: Vec<PlayerBrief>) {
        let mut briefs = briefs;
        briefs.sort_by_key(|b| b.id);
        let spawns = pick_spawn_points(&self.map, briefs.len().max(1));
        let mut players = BTreeMap::new();
        for (i, b) in briefs.iter().enumerate() {
            let pos = spawns[i];
            players.insert(b.id, PlayerState::new(b.id, &b.name, pos, spawn_yaw(pos)));
        }
        if !players.contains_key(&self.my_id) {
            let pos = spawns.first().copied().unwrap_or(Vector3::new(-8.0, 0.0, 32.0));
            players.insert(self.my_id, PlayerState::new(self.my_id, &self.profile.name, pos, spawn_yaw(pos)));
        }
        let seed = now_seed();
        let rng = Rng::new(seed);
        self.enter_game(Mode::Arena, duration, Vec::new(), players, rng);
    }

    fn send_snapshot(&self, g: &Game) {
        let Some(h) = &self.host else { return };
        let players: Vec<PlayerSnap> = g
            .players
            .values()
            .map(|p| PlayerSnap {
                id: p.id,
                x: p.pos.x,
                y: p.pos.y,
                z: p.pos.z,
                yaw: p.yaw,
                pitch: p.pitch,
                score: p.stats.score,
                kills: p.stats.kills,
                headshots: p.stats.headshots,
                shots: p.stats.shots,
                hits: p.stats.hits,
                damage: p.stats.damage,
                streak: p.stats.streak,
                best_streak: p.stats.best_streak,
                hp: p.hp,
                alive: p.alive,
                crouch: p.crouch,
                respawn_ms: (p.respawn.max(0.0) * 1000.0) as u32,
                invuln_ms: (p.invuln.max(0.0) * 1000.0) as u32,
            })
            .collect();
        h.broadcast(&S2C::Snapshot {
            remaining_ms: (g.time_left.max(0.0) * 1000.0) as u32,
            players,
        });
    }

    fn apply_snapshot(&mut self, g: &mut Game, remaining_ms: u32, players: &[PlayerSnap]) {
        if self.is_host {
            return;
        }
        g.time_left = remaining_ms as f32 / 1000.0;
        if g.players.len() != players.len() {
            g.players.retain(|id, _| *id == self.my_id || players.iter().any(|s| s.id == *id));
        }
        let my_id = self.my_id;
        for s in players {
            let snap_stats = PlayerStats {
                score: s.score,
                kills: s.kills,
                headshots: s.headshots,
                shots: s.shots,
                hits: s.hits,
                damage: s.damage,
                streak: s.streak,
                best_streak: s.best_streak,
            };
            if s.id == my_id {
                let Some(me) = g.players.get_mut(&my_id) else { continue };
                let was_alive = me.alive;
                let local_shots = me.stats.shots;
                me.stats = PlayerStats { shots: snap_stats.shots.max(local_shots), ..snap_stats };
                me.hp = s.hp;
                me.alive = s.alive;
                me.respawn = s.respawn_ms as f32 / 1000.0;
                me.invuln = s.invuln_ms as f32 / 1000.0;
                if s.alive && !was_alive {
                    // Respawned by the host: teleport to the host's spawn point.
                    me.place_at(Vector3::new(s.x, s.y, s.z), s.yaw);
                    me.pitch = s.pitch;
                    me.flash = 0.0;
                    self.audio.play("respawn", -5.0, 1.0);
                }
            } else if let Some(p) = g.players.get_mut(&s.id) {
                let was_alive = p.alive;
                p.target = Vector3::new(s.x, s.y, s.z);
                p.has_target = true;
                p.yaw = s.yaw;
                p.pitch = s.pitch;
                p.stats = snap_stats;
                p.hp = s.hp;
                p.alive = s.alive;
                p.crouch = s.crouch;
                p.respawn = s.respawn_ms as f32 / 1000.0;
                p.invuln = s.invuln_ms as f32 / 1000.0;
                if s.alive && !was_alive {
                    p.pos = p.target;
                }
            }
        }
    }

    fn on_hit_from_host(
        &mut self,
        g: &mut Game,
        by: u32,
        target: u32,
        part: u8,
        dmg: i32,
        hp: i32,
        killed: bool,
        hit_pos: Vector3,
    ) {
        if let Some(p) = g.players.get_mut(&target) {
            p.hp = hp.max(0);
            p.flash = 0.14;
            if killed {
                p.alive = false;
                p.hp = 0;
                p.respawn = PVP_RESPAWN_DELAY;
                p.invuln = 0.0;
            }
        }
        if by == self.my_id {
            self.audio.play(if part == 1 { "head" } else { "hit" }, -1.0, 1.0);
            if let Some(me) = g.players.get_mut(&self.my_id) {
                me.stats.record_hit(part, killed);
            }
        }
        self.hit_fx(g, by, part, killed, hit_pos, dmg);
    }

    fn hit_fx(&mut self, g: &mut Game, by: u32, part: u8, killed: bool, hit_pos: Vector3, dmg: i32) {
        let (kname, streak) = g
            .players
            .get(&by)
            .map(|p| (p.name.clone(), p.stats.streak))
            .unwrap_or_else(|| (String::from("?"), 0));
        let own = by == self.my_id;
        self.world.spawn_burst(hit_pos, if part == 1 { 4 } else { 3 }, if killed { 15 } else { 7 }, if killed { 5.2 } else { 3.6 });
        if killed {
            self.world.spawn_burst(hit_pos, 2, 18, 5.6);
            self.audio.play("kill", if own { -1.0 } else { -9.0 }, if part == 1 { 1.08 } else { 1.0 });
        }
        if own {
            g.hitmarker_t = g.hitmarker_t.max(0.18);
            g.hitmarker_head = part == 1;
            if killed {
                g.killmark_t = 0.55;
                g.streak_val = streak;
                g.streak_t = 1.8;
            }
            push_popup(
                g,
                hit_pos,
                format!("+{}", dmg),
                if part == 1 { TAG_GOLD } else { TAG_TEXT },
                part == 1 || killed,
                Vector2::new(0.0, -6.0),
                0.8,
            );
            if killed {
                push_popup(g, hit_pos, "+50".to_string(), TAG_GOLD, true, Vector2::new(18.0, -28.0), 1.05);
                let extra = if streak >= 2 { format!("  СЕРИЯ x{}", streak) } else { String::new() };
                let what = if self.in_online { "ИГРОКА" } else { "ЦЕЛЬ" };
                g.feed.push(FeedItem { text: format!("ВЫ УСТРАНИЛИ {}  +{}{}", what, dmg + 50, extra), tag: TAG_GOLD, t: 0.0 });
            }
        } else if killed {
            let what = if self.in_online { "устранил игрока" } else { "обнулил цель" };
            g.feed.push(FeedItem { text: format!("{} {}", kname, what), tag: TAG_MUTED, t: 0.0 });
        }
        if g.feed.len() > 6 {
            let extra = g.feed.len() - 6;
            g.feed.drain(..extra);
        }
    }

    fn apply_hit_enemy(&mut self, g: &mut Game, by: u32, idx: usize, part: u8) {
        let mode = g.mode;
        if !g.enemies[idx].alive {
            return;
        }
        let part = if part == 1 { 1u8 } else { 0u8 };
        let dmg = damage_for(part) as i32;
        let (hit_pos, killed) = {
            let e = &mut g.enemies[idx];
            e.hp -= dmg;
            e.flash = 0.13;
            let killed = e.hp <= 0;
            let pos = if part == 1 { e.head_center() } else { e.body_center() };
            if killed {
                mark_dead(e, mode);
            }
            (pos, killed)
        };
        if !g.players.contains_key(&by) {
            return;
        }
        g.players.get_mut(&by).unwrap().stats.record_hit(part, killed);
        self.hit_fx(g, by, part, killed, hit_pos, dmg);
    }

    /// Host-authoritative PvP hit: validates the target, applies damage, broadcasts, feeds FX.
    fn apply_hit_player_host(&mut self, g: &mut Game, by: u32, target: u32, part: u8) {
        if by == target {
            return;
        }
        let part = if part == 1 { 1u8 } else { 0u8 };
        let dmg = damage_for(part) as i32;
        let shooter_alive = g.players.get(&by).map(|p| p.alive).unwrap_or(false);
        let target_state = g.players.get(&target).map(|p| (p.alive, p.invuln));
        let Some((target_alive, target_invuln)) = target_state else { return };
        if !shooter_alive || !target_alive || target_invuln > 0.0 {
            return;
        }
        let (hit_pos, killed, hp_after) = {
            let t = g.players.get_mut(&target).unwrap();
            t.hp = (t.hp - dmg).max(0);
            t.flash = 0.13;
            let killed = t.hp <= 0;
            let pos = if part == 1 { t.head_center() } else { t.body_center() };
            if killed {
                t.alive = false;
                t.respawn = PVP_RESPAWN_DELAY;
                t.invuln = 0.0;
            }
            (pos, killed, t.hp)
        };
        if let Some(shooter) = g.players.get_mut(&by) {
            shooter.stats.record_hit(part, killed);
        }
        if self.in_online && self.is_host {
            if let Some(h) = &self.host {
                h.broadcast(&S2C::Hit {
                    by,
                    target,
                    part,
                    dmg,
                    hp: hp_after,
                    killed,
                    x: hit_pos.x,
                    y: hit_pos.y,
                    z: hit_pos.z,
                });
            }
        }
        self.hit_fx(g, by, part, killed, hit_pos, dmg);
    }

    fn try_fire(&mut self, g: &mut Game) {
        if g.pre_t > 0.0 || (!g.mode.endless() && g.time_left <= 0.0) || g.paused {
            return;
        }
        let (yaw, pitch, eye, stance) = match g.players.get(&self.my_id) {
            Some(m) if m.alive => (m.yaw, m.pitch, m.eye(), if m.grounded { m.crouch_amt } else { 0.0 }),
            _ => return,
        };
        let Some(dir) = g.weapon.fire(yaw, pitch, self.profile.weapon, stance) else { return };
        g.shot_pulse = (g.shot_pulse + 0.8).min(1.6);
        self.audio.play("shoot", -3.0, 0.97 + ((g.elapsed * 37.0).sin() * 0.03));
        if let Some(me) = g.players.get_mut(&self.my_id) {
            me.stats.record_shot();
        }
        let online_match = self.in_online;
        if online_match && !self.is_host {
            if let Some(c) = &self.client {
                let me = &g.players[&self.my_id];
                c.send(&C2S::State { x: me.pos.x, y: me.pos.y, z: me.pos.z, yaw, pitch, crouch: me.crouch });
                c.send(&C2S::Fire { dir: [dir.x, dir.y, dir.z] });
                g.state_t = 0.0;
            }
        }
        let origin = eye;
        let wall_t = self.map.raycast(origin, dir, 160.0);
        if online_match {
            // PvP hitscan: only living, vulnerable opponent players.
            let hit = raycast_players(&g.players, self.my_id, origin, dir, wall_t);
            let (end, burst_kind) = match &hit {
                Some(h) => (h.point, if h.part == 1 { 4u8 } else { 1u8 }),
                None => (origin + dir * wall_t, 0u8),
            };
            if hit.is_some() || wall_t < 160.0 {
                self.world.spawn_burst(end, burst_kind, if hit.is_some() { 4 } else { 3 }, 2.6);
            }
            if let Some(h) = &hit {
                let (part, target, _point) = (h.part, h.id, h.point);
                // Immediate shot feedback; the authoritative hit FX (popup, burst,
                // hitmarker, kill feed) arrive via hit_fx when the host confirms.
                if self.is_host {
                    self.audio.play(if part == 1 { "head" } else { "hit" }, -1.0, 1.0);
                    self.apply_hit_player_host(g, self.my_id, target, part);
                }
            }
        } else {
            // Solo training: bots.
            let hit = raycast_enemies(&g.enemies, origin, dir, wall_t);
            let (end, burst_kind) = match &hit {
                Some(h) => (h.point, if h.part == 1 { 4u8 } else { 1u8 }),
                None => (origin + dir * wall_t, 0u8),
            };
            if hit.is_some() || wall_t < 160.0 {
                self.world.spawn_burst(end, burst_kind, if hit.is_some() { 4 } else { 3 }, 2.6);
            }
            if let Some(h) = &hit {
                let part = h.part;
                g.hitmarker_t = 0.16;
                g.hitmarker_head = part == 1;
                self.audio.play(if part == 1 { "head" } else { "hit" }, -1.0, 1.0);
                self.apply_hit_enemy(g, self.my_id, h.index, part);
            }
        }
    }

    fn finish_match(&mut self, g: &Game, online: bool) {
        let rows = make_results(&g.players);
        if online && self.is_host {
            if let Some(h) = &self.host {
                h.broadcast(&S2C::Results { duration: g.duration, rows: rows.clone() });
            }
        }
        self.apply_results(rows, g.mode, g.duration, online,g.modified_rules);
    }

    fn apply_results(&mut self, rows: Vec<ResultRow>, mode: Mode, duration: u16, online: bool, modified:bool) {
        self.save_own_record(&rows, mode, duration, online,modified);
        self.game = None;
        self.world.clear_dynamic();
        self.release_mouse();
        self.results = rows;
        self.results_mode = mode;
        self.results_duration = duration;
        self.results_map = self.map_id;
        self.results_online = online;
        self.countdown = None;
        self.focus = None;
        self.screen = Screen::Results;
        self.audio.play("go", -6.0, 0.72);
    }

    fn save_own_record(&mut self, rows: &[ResultRow], mode: Mode, duration: u16, online: bool,modified:bool) {
        let Some(pos) = rows.iter().position(|r| r.id == self.my_id) else { return };
        let r = &rows[pos];
        let entry = RecordEntry {
            rules:if modified {"mixed".into()}else{self.rules(mode)},
            mode: mode.key().to_string(),
            map: self.map_id.id(),
            duration,
            score: r.score,
            accuracy: r.accuracy,
            kills: r.kills,
            headshots: r.headshots,
            date: save::today_string(),
            online,
            name: r.name.clone(),
            place: (pos + 1) as u32,
            players: rows.len() as u32,
        };
        self.profile.add_record(entry);
        if !save::save_profile(&self.profile) { self.set_toast("Не удалось сохранить рекорд на диск", 1); }
    }

    fn on_results_from_host(&mut self, duration: u16, rows: Vec<ResultRow>) {
        self.apply_results(rows, Mode::Arena, duration, true,false);
    }

    fn on_return_to_lobby_client(&mut self) {
        if self.client.is_none() {
            return;
        }
        self.cleanup_match();
        self.ensure_active_map(self.lobby_map);
        self.results.clear();
        self.countdown = None;
        self.focus = None;
        self.chat_buf.clear();
        self.screen = Screen::Lobby;
        self.chat_log.push(ChatLine {
            from: String::new(),
            text: "Возврат в лобби. Приготовьтесь к следующему матчу!".into(),
            system: true,
            t: 0.0,
        });
        self.audio.play("click", -6.0, 1.0);
    }

    fn return_to_lobby_host(&mut self) {
        let mut roster: Vec<LobbyPlayer> = vec![LobbyPlayer {
            id: 0,
            name: self.profile.name.clone(),
            ready: true,
            is_host: true,
        }];
        let mut clients: Vec<LobbyPlayer> = self.lobby_players.iter().filter(|p| !p.is_host).cloned().collect();
        clients.sort_by_key(|p| p.id);
        for c in clients {
            roster.push(LobbyPlayer { id: c.id, name: c.name, ready: false, is_host: false });
        }
        self.lobby_players = roster;
        self.results.clear();
        self.countdown = None;
        self.focus = None;
        self.chat_buf.clear();
        self.world.clear_dynamic();
        self.screen = Screen::Lobby;
        self.chat_log.push(ChatLine {
            from: String::new(),
            text: "Возврат в лобби. Приготовьтесь к следующему матчу!".into(),
            system: true,
            t: 0.0,
        });
        if let Some(h) = &self.host {
            h.broadcast(&S2C::ReturnToLobby);
            h.broadcast(&S2C::Lobby {
                duel:false,
                players: self.lobby_players.clone(),
                duration: self.lobby_duration,
                map: self.lobby_map.id(),
                in_game: false,
            });
        }
    }

    pub fn focus_lost(&mut self) {
        if self.screen==Screen::Drill && self.hall.run.as_ref().is_some_and(|r|!r.paused) {self.hall_action(Cmd::Pause);}
        if self.game.as_ref().is_some_and(|g| !g.paused) { self.toggle_pause(); }
    }

    pub fn shutdown(&mut self) {
        if self.screen==Screen::Hall {save::save_profile(&self.profile);}
        if self.screen == Screen::Settings { self.save_settings(); }
        self.cleanup_online();
        self.audio.stop_all();
        self.release_mouse();
    }

    fn toggle_pause(&mut self) {
        let paused = {
            let Some(g) = self.game.as_mut() else { return };
            g.paused = !g.paused;
            g.paused
        };
        if paused {
            self.release_mouse();
        } else {
            self.capture_mouse();
        }
        self.audio.play("click", -6.0, 1.0);
    }

    // ------------------------------------------------------------------ frame update

    pub fn update(&mut self, dt_in: f32, frame_dt: f32) {
        let dt = dt_in.clamp(0.0, 0.05);
        self.time += dt;
        if frame_dt > 0.0 {
            self.fps = self.fps * 0.92 + (1.0 / frame_dt) * 0.08;
        }
        if let Some(t) = &mut self.toast {
            t.t += dt;
            if t.t > 3.8 {
                self.toast = None;
            }
        }
        self.poll_net();
        if self.screen==Screen::Playing && !self.game.as_ref().and_then(|g|g.players.get(&self.my_id)).is_some_and(|p|p.alive){
            self.aim=Default::default();
        }
        self.aim.advance(dt);
        if self.connecting {
            self.connect_t += dt;
            if self.connect_t > 6.5 {
                self.on_client_disconnected("Не удалось подключиться к хосту (тайм-аут)".into());
            }
        }
        match self.screen {
            Screen::Drill=>self.update_drill(dt_in),
            Screen::Lobby => {
                if self.is_host {
                    self.update_host_countdown(dt);
                } else if let Some(mut c) = self.countdown {
                    c -= dt;
                    self.countdown = if c <= 0.0 { None } else { Some(c) };
                }
            }
            Screen::Playing => self.update_game(dt),
            _ => {}
        }
        if matches!(self.screen,Screen::Drill|Screen::Report){return;}
        let playing = self.screen == Screen::Playing && self.game.is_some();
        if playing {
            if let Some(g) = &self.game {
                let me = g.players.get(&self.my_id);
                let (eye, yaw, pitch) = match me {
                    Some(m) => {
                        let (yaw, pitch) = g.weapon.kick.view(m.yaw, m.pitch);
                        (m.eye(), yaw, pitch)
                    }
                    None => (Vector3::new(0.0, 1.65, 0.0), 0.0, 0.0),
                };
                // Eye height follows platforms/jumps, but there is no walking bob or shake.
                self.world.camera_fps(eye, yaw, pitch, self.aim.fov(self.profile.fov));
                if g.paused && !self.in_online { return; }
                self.world.sync_enemies(&g.enemies);
                self.world.sync_players(&g.players, self.my_id);
                self.world.update_fx(dt);
            }
            self.world.animate(dt);
        } else {
            self.world.camera_menu(self.time);
            self.world.update_fx(dt);
            self.world.animate(dt);
        }
    }

    fn update_game(&mut self, dt: f32) {
        let online = self.in_online;
        let Some(mut g) = self.game.take() else { return };
        let solo_paused = !online && g.paused;
        if !solo_paused {
            g.weapon.advance(dt, self.fire_held, self.profile.weapon);
            g.hitmarker_t = (g.hitmarker_t - dt).max(0.0);
            g.killmark_t = (g.killmark_t - dt).max(0.0);
            g.streak_t = (g.streak_t - dt).max(0.0);
            g.shot_pulse = (g.shot_pulse - dt * 7.0).max(0.0);
            for p in g.players.values_mut() {
                p.flash = (p.flash - dt).max(0.0);
            }
            for p in g.popups.iter_mut() {
                p.t += dt;
            }
            g.popups.retain(|p| p.t < p.life);
            for f in g.feed.iter_mut() {
                f.t += dt;
            }
            g.feed.retain(|f| f.t < 5.0);
            if g.pre_t > 0.0 {
                g.pre_t -= dt;
                if g.pre_t <= 0.0 {
                    self.audio.play("go", -1.0, 1.0);
                }
            }
            if g.pre_t <= 0.0 { g.elapsed += dt; }
            let me_alive = g.players.get(&self.my_id).map(|p| p.alive).unwrap_or(true);
            let time_ok = g.mode.endless() || g.time_left > 0.0;
            let local_control = !g.paused && g.pre_t <= 0.0 && time_ok && me_alive;
            if local_control {
                let inp = Input::singleton();
                let yaw = g.players.get(&self.my_id).map(|m| m.yaw).unwrap_or(0.0);
                let jump_down = inp.is_physical_key_pressed(Key::SPACE);
                if jump_down && !self.jump_down { self.jump_buffer = 0.10; }
                let jump_pressed = self.jump_buffer > 0.0 && g.players.get(&self.my_id).is_some_and(|p| p.grounded);
                self.jump_buffer = if jump_pressed { 0.0 } else { (self.jump_buffer - dt).max(0.0) };
                self.jump_down = jump_down;
                let crouch = inp.is_physical_key_pressed(Key::CTRL) || inp.is_physical_key_pressed(Key::C);
                let fwd_x = -yaw.sin();
                let fwd_z = -yaw.cos();
                let right_x = yaw.cos();
                let right_z = -yaw.sin();
                let mut wx = 0.0f32;
                let mut wz = 0.0f32;
                if inp.is_physical_key_pressed(Key::W) {
                    wx += fwd_x;
                    wz += fwd_z;
                }
                if inp.is_physical_key_pressed(Key::S) {
                    wx -= fwd_x;
                    wz -= fwd_z;
                }
                if inp.is_physical_key_pressed(Key::D) {
                    wx += right_x;
                    wz += right_z;
                }
                if inp.is_physical_key_pressed(Key::A) {
                    wx -= right_x;
                    wz -= right_z;
                }
                let l = (wx * wx + wz * wz).sqrt();
                let wish = if l > 0.001 {
                    Vector3::new(wx / l, 0.0, wz / l)
                } else {
                    Vector3::new(0.0, 0.0, 0.0)
                };
                if let Some(me) = g.players.get_mut(&self.my_id) {
                    // Gravity, step-up platforms, jumping, crouch and landing are shared physics.
                    me.step_move(&self.map, wish, jump_pressed, crouch, dt);
                }
            } else {
                self.jump_down = false;
                self.jump_buffer = 0.0;
                if !me_alive { g.weapon.kick = Default::default(); }
                if online && g.paused && me_alive && g.pre_t <= 0.0 {
                    if let Some(me) = g.players.get_mut(&self.my_id) {
                        me.step_move(&self.map, Vector3::ZERO, false, false, dt);
                    }
                }
            }
            if local_control
                && (self.fire_held || self.fire_tap)
                && Input::singleton().get_mouse_mode() == MouseMode::CAPTURED
            {
                self.try_fire(&mut g);
                if !self.fire_held {
                    if let Some(me) = g.players.get_mut(&self.my_id) {
                        g.weapon.release(&mut me.yaw, &mut me.pitch);
                    }
                }
            }
            self.fire_tap = false;
            let host_sim = !online || self.is_host;
            if host_sim {
                if g.pre_t <= 0.0 && time_ok {
                    if !g.mode.endless() {
                        g.time_left -= dt;
                    }
                    if online {
                        // PvP: decrement timers and respawn dead players at safe points.
                        let mut to_respawn: Vec<u32> = Vec::new();
                        let my_id = self.my_id;
                        for p in g.players.values_mut() {
                            if p.id != my_id {
                                p.tick_crouch(dt);
                            }
                            if p.alive {
                                if p.invuln > 0.0 {
                                    p.invuln = (p.invuln - dt).max(0.0);
                                }
                                if p.spawn_hold > 0.0 {
                                    p.spawn_hold = (p.spawn_hold - dt).max(0.0);
                                }
                            } else {
                                p.respawn -= dt;
                                if p.respawn <= 0.0 {
                                    to_respawn.push(p.id);
                                }
                            }
                        }
                        for id in to_respawn {
                            let avoid: Vec<Vector3> = g
                                .players
                                .values()
                                .filter(|p| p.alive && p.id != id)
                                .map(|p| p.pos)
                                .collect();
                            let pos = pick_respawn(&self.map, &mut g.rng, &avoid);
                            if let Some(p) = g.players.get_mut(&id) {
                                p.place_at(pos, spawn_yaw(pos));
                                p.hp = MAX_HP;
                                p.alive = true;
                                p.respawn = 0.0;
                                p.invuln = PVP_INVULN;
                                p.flash = 0.0;
                                p.spawn_hold = 0.22;
                            }
                            if id == self.my_id {
                                self.audio.play("respawn", -5.0, 1.0);
                            }
                        }
                    } else {
                        let avoid = [g.players[&self.my_id].pos];
                        let mode = g.mode;
                        let elapsed = g.elapsed;
                        update_enemies(&mut g.enemies, mode, &self.map, dt, elapsed, &mut g.rng, &avoid);
                    }
                    if !g.mode.endless() && g.time_left <= 0.0 {
                        g.time_left = 0.0;
                        self.finish_match(&g, online);
                        return;
                    }
                    if online && self.is_host {
                        g.snap_t += dt;
                        if g.snap_t >= 1.0 / 30.0 {
                            g.snap_t %= 1.0 / 30.0;
                            self.send_snapshot(&g);
                        }
                    }
                }
            } else {
                // Online client: interpolate remote players and stream local state.
                let kp = 1.0 - (-dt * 18.0).exp();
                let my_id = self.my_id;
                for p in g.players.values_mut() {
                    if p.id != my_id {
                        p.tick_crouch(dt);
                        if p.has_target && p.alive {
                            p.pos = p.pos.lerp(p.target, kp);
                        }
                    }
                }
                g.state_t += dt;
                if g.state_t >= 1.0 / 30.0 {
                    g.state_t %= 1.0 / 30.0;
                    if let Some(me) = g.players.get(&my_id) {
                        if me.alive {
                            let msg = C2S::State {
                                x: me.pos.x,
                                y: me.pos.y,
                                z: me.pos.z,
                                yaw: me.yaw,
                                pitch: me.pitch,
                                crouch: me.crouch,
                            };
                            if let Some(c) = &self.client {
                                c.send(&msg);
                            }
                        }
                    }
                }
            }
        }
        self.game = Some(g);
    }

    // ------------------------------------------------------------------ input

    pub fn on_input(&mut self, event: Gd<InputEvent>) {
        // F11 toggles fullscreen in any screen (even while typing in a field).
        if let Ok(ek) = event.clone().try_cast::<InputEventKey>() {
            if ek.is_pressed() && !ek.is_echo() && ek.get_keycode() == Key::F11 {
                self.toggle_fullscreen();
                return;
            }
        }
        if self.focus.is_some() {
            if let Ok(ek) = event.clone().try_cast::<InputEventKey>() {
                if ek.is_pressed() {
                    self.on_key_typed(&ek);
                }
                return;
            }
        }
        if let Ok(ek) = event.clone().try_cast::<InputEventKey>() {
            if ek.is_pressed() && !ek.is_echo() {
                let key = ek.get_keycode();
                match self.screen {
                    Screen::Hall|Screen::Drill|Screen::Report=>self.hall_key(key),
                    Screen::Playing => {
                        if key == Key::ESCAPE && self.game.is_some() {
                            self.toggle_pause();
                        } else if self.game.as_ref().is_some_and(|g| g.paused) {
                            let i = self.profile.weapon.preset;
                            let action = match key {
                                Key::TAB => WeaponControl::Tab(!self.recoil_tab),
                                Key::SPACE | Key::ENTER | Key::KP_ENTER => WeaponControl::Switch,
                                Key::LEFT => WeaponControl::Adjust(-5),
                                Key::RIGHT => WeaponControl::Adjust(5),
                                Key::UP => WeaponControl::Choose((i + 3) % 4),
                                Key::DOWN => WeaponControl::Choose((i + 1) % 4),
                                _ if ek.get_physical_keycode() == Key::R || key == Key::R => WeaponControl::Reset,
                                _ => return,
                            };
                            self.handle_action(UiAction::Weapon(action));
                        } else if key == Key::SPACE {
                            self.jump_buffer = 0.10;
                        }
                    }
                    Screen::Lobby => {
                        if key == Key::ESCAPE {
                            self.focus = None;
                        } else if key == Key::ENTER || key == Key::KP_ENTER {
                            if self.chat_buf.is_empty() {
                                self.focus = Some(Focus::Chat);
                            } else {
                                self.send_chat();
                            }
                        }
                    }
                    Screen::Settings => {
                        if key == Key::ESCAPE {
                            self.handle_action(UiAction::SettingsBack);
                        }
                    }
                    Screen::Solo | Screen::HostSetup | Screen::JoinSetup | Screen::Records => {
                        if key == Key::ESCAPE && self.connecting {
                            self.leave_to_main(None);
                        } else if key == Key::ESCAPE {
                            self.handle_action(UiAction::GotoMain);
                        } else if key == Key::ENTER && self.screen == Screen::Solo {
                            self.handle_action(UiAction::StartSolo);
                        } else if key == Key::ENTER && self.screen == Screen::JoinSetup {
                            self.handle_action(UiAction::JoinLobby);
                        }
                    }
                    Screen::Results => {
                        if key == Key::ESCAPE {
                            self.handle_action(UiAction::ResultsLeave);
                        }
                    }
                    Screen::Main => {}
                }
            }
            return;
        }
        if matches!(self.screen,Screen::Playing|Screen::Drill) {
            if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
                if mb.get_button_index()==MouseButton::RIGHT {
                    self.aim.held=mb.is_pressed() && Input::singleton().get_mouse_mode()==MouseMode::CAPTURED;
                    return;
                }
                if mb.get_button_index() == MouseButton::LEFT {
                    let captured = Input::singleton().get_mouse_mode() == MouseMode::CAPTURED;
                    if !mb.is_pressed() { self.end_burst(); }
                    self.fire_held = mb.is_pressed() && captured && (self.game.is_some()||self.screen==Screen::Drill);
                    self.fire_tap |= self.fire_held;
                    return;
                }
            }
        }
        if let Ok(mm) = event.try_cast::<InputEventMouseMotion>() {
            let captured = Input::singleton().get_mouse_mode() == MouseMode::CAPTURED;
            if !captured {
                self.mouse_pos = mm.get_position();
            }
            if self.screen==Screen::Drill && captured {
                if let Some(r)=self.hall.run.as_mut().filter(|r| !r.paused && r.pre<=0.) {
                    let m=mm.get_screen_relative()*(self.profile.deg_per_count().to_radians()/self.aim.zoom());
                    r.look(m.x,m.y);
                }
            }
            if self.screen == Screen::Playing && captured {
                if let Some(g) = &mut self.game {
                    if !g.paused && g.pre_t <= 0.0 {
                        // Screen-space counts: `get_relative()` is scaled by the
                        // canvas_items stretch and breaks cm/360 on any other window size.
                        let rel = mm.get_screen_relative();
                        // Wide sanity clamp: drops teleport spikes, keeps fast flicks whole.
                        let rx = rel.x.clamp(-10_000.0, 10_000.0);
                        let ry = rel.y.clamp(-10_000.0, 10_000.0);
                        let s = self.profile.deg_per_count().to_radians()/self.aim.zoom();
                        let my_id = self.my_id;
                        if let Some(me) = g.players.get_mut(&my_id) {
                            if me.alive {
                                me.yaw -= rx * s;
                                let rise = g.weapon.kick.rise.to_radians();
                                me.pitch = (me.pitch + rise - ry * s).clamp(-1.5533, 1.5533) - rise;
                            }
                        }
                    }
                }
            }
        }
    }

    fn on_key_typed(&mut self, ek: &Gd<InputEventKey>) {
        let Some(focus) = self.focus else { return };
        let key = ek.get_keycode();
        if key == Key::BACKSPACE {
            self.buf_mut(focus).pop();
            return;
        }
        if key == Key::ENTER || key == Key::KP_ENTER {
            if focus == Focus::Chat {
                self.send_chat();
            } else {
                self.commit_focus();
            }
            return;
        }
        if key == Key::ESCAPE {
            if focus == Focus::Chat {
                self.chat_buf.clear();
                self.focus = None;
            } else {
                self.commit_focus();
            }
            return;
        }
        if key == Key::TAB {
            self.commit_focus();
            return;
        }
        let u = ek.get_unicode();
        if u >= 32 {
            let Some(ch) = char::from_u32(u) else { return };
            if ch.is_control() {
                return;
            }
            let (max_chars, allowed): (usize, fn(char) -> bool) = match focus {
                Focus::Name => (16, |c| c != '\n' && c != '\r' && c != '\t'),
                Focus::Ip => (40, |c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':'),
                Focus::Port => (5, |c| c.is_ascii_digit()),
                Focus::Chat => (140, |c| c != '\n' && c != '\r' && c != '\t'),
                Focus::Cm | Focus::Dpi | Focus::Fov => (7, |c| c.is_ascii_digit() || c == '.' || c == ','),
            };
            if !allowed(ch) {
                return;
            }
            if focus == Focus::Chat {
                if self.chat_buf.chars().count() < max_chars {
                    self.chat_buf.push(ch);
                }
            } else {
                let buf = self.buf_mut(focus);
                if buf.chars().count() < max_chars {
                    buf.push(ch);
                }
            }
        }
    }

    pub fn on_gui_input(&mut self, event: Gd<InputEvent>) {
        if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            if mb.is_pressed() && mb.get_button_index() == MouseButton::LEFT {
                let pos = mb.get_position();
                self.mouse_pos = pos;
                let hit = self
                    .zones
                    .iter()
                    .rev()
                    .find(|z| {
                        pos.x >= z.rect.position.x
                            && pos.y >= z.rect.position.y
                            && pos.x < z.rect.position.x + z.rect.size.x
                            && pos.y < z.rect.position.y + z.rect.size.y
                    })
                    .map(|z| z.action.clone());
                if let Some(action) = hit {
                    self.handle_action(action);
                } else if self.focus.is_some() {
                    self.commit_focus();
                }
            }
        }
        if let Ok(mm) = event.try_cast::<InputEventMouseMotion>() {
            if Input::singleton().get_mouse_mode() != MouseMode::CAPTURED {
                self.mouse_pos = mm.get_position();
            }
        }
    }
}
