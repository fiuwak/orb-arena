use crate::sim::ResultRow;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

// Reaction duels now share moving targets; old clients would see stationary ones.
pub const PROTOCOL: u8 = 5;

// Bound each message before allocating. A peer can never accumulate a partial
// line larger than the protocol limit in the reader.
fn messages(stream: TcpStream, limit: u64) -> impl Iterator<Item=String> {
    let mut reader = BufReader::new(stream);
    std::iter::from_fn(move || {
        let mut line = String::new();
        reader.by_ref().take(limit).read_line(&mut line).ok()?;
        line.ends_with('\n').then_some(line)
    })
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum C2S {
    DuelDone { score: crate::drills::Score },
    Hello { name: String, #[serde(default)] protocol: u8 },
    Chat { text: String },
    Ready { ready: bool },
    Fire { dir: [f32; 3] },
    State {
        x: f32,
        y: f32,
        z: f32,
        yaw: f32,
        pitch: f32,
        #[serde(default)]
        crouch: bool,
    },
    Ping { id: u32 },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum S2C {
    DuelStart { seed:u64 },
    DuelDone { score:crate::drills::Score },
    Reject { reason: String },
    Welcome {
        id: u32,
        #[serde(default)]
        protocol: u8,
        host_name: String,
        duration: u16,
        #[serde(default)]
        map: u8,
    },
    Lobby {
        #[serde(default)]
        duel: bool,
        players: Vec<LobbyPlayer>,
        duration: u16,
        #[serde(default)]
        map: u8,
        in_game: bool,
    },
    Chat { from: String, text: String, system: bool },
    Countdown { secs: u8 },
    Start {
        duration: u16,
        #[serde(default)]
        map: u8,
        players: Vec<PlayerBrief>,
    },
    Snapshot { remaining_ms: u32, players: Vec<PlayerSnap> },
    Hit { by: u32, target: u32, part: u8, dmg: i32, hp: i32, killed: bool, x: f32, y: f32, z: f32 },
    Results { duration: u16, rows: Vec<ResultRow> },
    ReturnToLobby,
    Closed { reason: String },
    Pong { id: u32 },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LobbyPlayer {
    pub id: u32,
    pub name: String,
    pub ready: bool,
    pub is_host: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlayerBrief {
    pub id: u32,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlayerSnap {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub score: i32,
    pub kills: u32,
    pub headshots: u32,
    pub shots: u32,
    pub hits: u32,
    pub damage: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub hp: i32,
    pub alive: bool,
    #[serde(default)]
    pub crouch: bool,
    pub respawn_ms: u32,
    pub invuln_ms: u32,
}

fn encode_s2c(m: &S2C) -> String {
    let mut s = serde_json::to_string(m).unwrap_or_else(|_| "{}".to_string());
    s.push('\n');
    s
}

fn encode_c2s(m: &C2S) -> String {
    let mut s = serde_json::to_string(m).unwrap_or_else(|_| "{}".to_string());
    s.push('\n');
    s
}

// ============================== HOST ==============================

pub enum HostEvent {
    Connected(u32),
    Disconnected(u32),
    Msg(u32, C2S),
    Stopped,
}

enum HostCmd {
    Broadcast(S2C),
    To(u32, S2C),
    Kick(u32, String),
    Shutdown,
}

pub struct HostNet {
    pub events: Receiver<HostEvent>,
    cmd_tx: Sender<HostCmd>,
    pub port: u16,
}

impl HostNet {
    pub fn start(port: u16) -> Result<HostNet, String> {
        let local = std::env::var_os("ORB_LOOPBACK_ONLY").is_some();
        Self::bind(if local { "127.0.0.1" } else { "0.0.0.0" }, port)
    }

    fn bind(ip: &str, port: u16) -> Result<HostNet, String> {
        let listener = TcpListener::bind((ip, port))
            .map_err(|e| format!("Не удалось занять порт {port}: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (ev_tx, ev_rx) = mpsc::sync_channel(1024);
        let (cmd_tx, cmd_rx) = mpsc::channel::<HostCmd>();
        thread::spawn(move || host_manager(listener, ev_tx, cmd_rx));
        Ok(HostNet { events: ev_rx, cmd_tx, port })
    }

    pub fn broadcast(&self, msg: &S2C) {
        let _ = self.cmd_tx.send(HostCmd::Broadcast(msg.clone()));
    }

    pub fn send_to(&self, id: u32, msg: &S2C) {
        let _ = self.cmd_tx.send(HostCmd::To(id, msg.clone()));
    }

    pub fn kick(&self, id: u32, reason: &str) {
        let _ = self.cmd_tx.send(HostCmd::Kick(id, reason.to_string()));
    }

    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(HostCmd::Shutdown);
    }
}

fn host_manager(listener: TcpListener, ev_tx: mpsc::SyncSender<HostEvent>, cmd_rx: Receiver<HostCmd>) {
    let mut next_id: u32 = 1;
    let mut writers: HashMap<u32, mpsc::SyncSender<String>> = HashMap::new();
    let (disc_tx, disc_rx) = mpsc::channel::<u32>();

    loop {
        // Commands from the game logic
        loop {
            match cmd_rx.try_recv() {
                Ok(HostCmd::Broadcast(m)) => {
                    let line = encode_s2c(&m);
                    writers.retain(|_, w| w.try_send(line.clone()).is_ok());
                }
                Ok(HostCmd::To(id, m)) => {
                    if let Some(w) = writers.get(&id) {
                        if w.try_send(encode_s2c(&m)).is_err() { writers.remove(&id); }
                    }
                }
                Ok(HostCmd::Kick(id, reason)) => {
                    if let Some(w) = writers.remove(&id) {
                        let _ = w.try_send(encode_s2c(&S2C::Closed { reason }));
                    }
                }
                Ok(HostCmd::Shutdown) => {
                    for (_, w) in writers.drain() {
                        let _ = w.try_send(encode_s2c(&S2C::Closed { reason: "Хост закрыл лобби".to_string() }));
                    }
                    let _ = ev_tx.send(HostEvent::Stopped);
                    return;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        // New connections
        loop {
            match listener.accept() {
                Ok((stream, _addr)) => {
                    if writers.len() >= 16 {
                        let mut s = stream;
                        let _ = s.write_all(encode_s2c(&S2C::Reject { reason: "Лобби переполнено".into() }).as_bytes());
                        let _ = s.flush();
                        continue;
                    }
                    let _ = stream.set_nodelay(true);
                    let _ = stream.set_nonblocking(false);
                    let id = next_id;
                    next_id = next_id.wrapping_add(1).max(1);
                    let rstream = match stream.try_clone() {
                        Ok(s) => s,
                        Err(_) => continue,
                    };
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                    let (wtx, wrx) = mpsc::sync_channel::<String>(96);
                    writers.insert(id, wtx);
                    if ev_tx.send(HostEvent::Connected(id)).is_err() { return; }
                    // Writer thread
                    let mut wstream = stream;
                    thread::spawn(move || {
                        for line in wrx {
                            if wstream.write_all(line.as_bytes()).is_err() {
                                break;
                            }
                            let _ = wstream.flush();
                        }
                        let _ = wstream.shutdown(Shutdown::Both);
                    });
                    // Reader thread
                    let ev_tx2 = ev_tx.clone();
                    let disc_tx2 = disc_tx.clone();
                    thread::spawn(move || {
                        for line in messages(rstream, 65536) {
                            if let Ok(m) = serde_json::from_str::<C2S>(&line) {
                                if ev_tx2.send(HostEvent::Msg(id, m)).is_err() { break; }
                            }
                        }
                        let _ = disc_tx2.send(id);
                        let _ = ev_tx2.send(HostEvent::Disconnected(id));
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        while let Ok(id) = disc_rx.try_recv() {
            writers.remove(&id);
        }

        thread::sleep(Duration::from_millis(4));
    }
}

// ============================== CLIENT ==============================

pub enum ClientEvent {
    Connected,
    Msg(S2C),
    Disconnected(String),
}

enum ClientCmd {
    Send(C2S),
    Close,
}

pub struct ClientNet {
    pub events: Receiver<ClientEvent>,
    cmd_tx: Sender<ClientCmd>,
}

impl ClientNet {
    pub fn connect_async(addr: String) -> ClientNet {
        let (ev_tx, ev_rx) = mpsc::sync_channel::<ClientEvent>(256);
        let (cmd_tx, cmd_rx) = mpsc::channel::<ClientCmd>();
        thread::spawn(move || {
            let addrs: Vec<_> = match addr.to_socket_addrs() {
                Ok(it) => it.collect(),
                Err(_) => {
                    let _ = ev_tx.send(ClientEvent::Disconnected("Некорректный адрес сервера".into()));
                    return;
                }
            };
            let mut stream_opt: Option<TcpStream> = None;
            for sa in addrs {
                if let Ok(s) = TcpStream::connect_timeout(&sa, Duration::from_millis(3000)) {
                    stream_opt = Some(s);
                    break;
                }
            }
            let Some(stream) = stream_opt else {
                let _ = ev_tx.send(ClientEvent::Disconnected("Не удалось подключиться к хосту".into()));
                return;
            };
            let _ = stream.set_nodelay(true);
            let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
            let rstream = match stream.try_clone() {
                Ok(s) => s,
                Err(_) => {
                    let _ = ev_tx.send(ClientEvent::Disconnected("Ошибка соединения".into()));
                    return;
                }
            };
            if ev_tx.send(ClientEvent::Connected).is_err() {
                return;
            }
            let closed = Arc::new(AtomicBool::new(false));
            let closed_r = closed.clone();
            let ev_tx_r = ev_tx.clone();
            thread::spawn(move || {
                for line in messages(rstream, 1_048_576) {
                    if let Ok(m) = serde_json::from_str::<S2C>(&line) {
                        if ev_tx_r.send(ClientEvent::Msg(m)).is_err() { break; }
                    }
                }
                if !closed_r.load(Ordering::Relaxed) {
                    let _ = ev_tx_r.send(ClientEvent::Disconnected("Соединение с хостом потеряно".into()));
                }
            });
            let mut wstream = stream;
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    ClientCmd::Send(m) => {
                        let line = encode_c2s(&m);
                        if wstream.write_all(line.as_bytes()).is_err() {
                            break;
                        }
                        if wstream.flush().is_err() {
                            break;
                        }
                    }
                    ClientCmd::Close => {
                        closed.store(true, Ordering::Relaxed);
                        let _ = wstream.shutdown(Shutdown::Both);
                        break;
                    }
                }
            }
            let _ = wstream.shutdown(Shutdown::Both);
        });
        ClientNet { events: ev_rx, cmd_tx }
    }

    pub fn send(&self, m: &C2S) {
        let _ = self.cmd_tx.send(ClientCmd::Send(m.clone()));
    }

    pub fn close(&self) {
        let _ = self.cmd_tx.send(ClientCmd::Close);
    }
}

// ============================== IP HELPERS ==============================

/// Returns (ip, adapter_name) for non-loopback IPv4 interfaces, Radmin VPN first.
pub fn list_local_ips() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Ok(ifaces) = local_ip_address::list_afinet_netifas() {
        for (name, ip) in ifaces {
            if let IpAddr::V4(v4) = ip {
                if !v4.is_loopback() && !v4.is_link_local() {
                    out.push((v4.to_string(), name));
                }
            }
        }
    }
    out.sort_by_key(|(ip, _)| {
        if ip.starts_with("26.") {
            0
        } else if ip.starts_with("192.168.") || ip.starts_with("10.") || ip.starts_with("172.") {
            1
        } else {
            2
        }
    });
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_handshake_fire_confirmation_and_disconnect() {
        let timeout = Duration::from_secs(3);
        let host = HostNet::bind("127.0.0.1", 0).unwrap();
        let client = ClientNet::connect_async(format!("127.0.0.1:{}", host.port));
        assert!(matches!(client.events.recv_timeout(timeout), Ok(ClientEvent::Connected)));
        client.send(&C2S::Hello { name: "Test".into(), protocol: PROTOCOL });
        assert!(matches!(host.events.recv_timeout(timeout), Ok(HostEvent::Connected(1))));
        assert!(matches!(host.events.recv_timeout(timeout), Ok(HostEvent::Msg(1,C2S::Hello { protocol: PROTOCOL, .. }))));
        host.send_to(1, &S2C::Welcome { id:1, host_name:"Host".into(), protocol: PROTOCOL, duration:60, map:0 });
        assert!(matches!(client.events.recv_timeout(timeout), Ok(ClientEvent::Msg(S2C::Welcome { id:1, .. }))));
        client.send(&C2S::Fire { dir:[0.,0.,-1.] });
        let Ok(HostEvent::Msg(1,C2S::Fire {dir})) = host.events.recv_timeout(timeout) else { panic!("fire missing") };
        assert_eq!(dir,[0.,0.,-1.]);
        host.broadcast(&S2C::Hit {by:1,target:0,part:0,dmg:20,hp:80,killed:false,x:0.,y:1.,z:-4.});
        assert!(matches!(client.events.recv_timeout(timeout), Ok(ClientEvent::Msg(S2C::Hit {hp:80,..}))));
        client.close();
        assert!(matches!(host.events.recv_timeout(timeout), Ok(HostEvent::Disconnected(1))));
        host.shutdown();
        assert!(matches!(host.events.recv_timeout(timeout), Ok(HostEvent::Stopped)));
    }

    #[test]
    fn legacy_network_messages_without_map_default_to_sandstone() {
        let welcome: S2C =
            serde_json::from_str(r#"{"t":"welcome","id":3,"host_name":"H","duration":60}"#).unwrap();
        match welcome {
            S2C::Welcome { map, .. } => assert_eq!(map, 0),
            other => panic!("unexpected {other:?}"),
        }
        let lobby: S2C = serde_json::from_str(
            r#"{"t":"lobby","players":[],"duration":60,"in_game":false}"#,
        )
        .unwrap();
        match lobby {
            S2C::Lobby { map, .. } => assert_eq!(map, 0),
            other => panic!("unexpected {other:?}"),
        }
        let start: S2C = serde_json::from_str(
            r#"{"t":"start","duration":60,"players":[{"id":1,"name":"A"}]}"#,
        )
        .unwrap();
        match start {
            S2C::Start { map, .. } => assert_eq!(map, 0),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn map_and_vertical_state_round_trip_through_json() {
        let start = S2C::Start {
            duration: 120,
            map: 4,
            players: vec![PlayerBrief { id: 7, name: "Хост".into() }],
        };
        let encoded = encode_s2c(&start);
        assert!(!encoded.contains('\n') || encoded.ends_with('\n'));
        let decoded: S2C = serde_json::from_str(encoded.trim()).unwrap();
        match decoded {
            S2C::Start { duration, map, players } => {
                assert_eq!(duration, 120);
                assert_eq!(map, 4);
                assert_eq!(players[0].id, 7);
            }
            other => panic!("unexpected {other:?}"),
        }

        let state = C2S::State { x: 1.5, y: 0.55, z: -2.25, yaw: 0.3, pitch: -0.2, crouch: true };
        let decoded: C2S = serde_json::from_str(encode_c2s(&state).trim()).unwrap();
        match decoded {
            C2S::State { x, y, z, yaw, pitch, crouch } => {
                assert_eq!((x, y, z), (1.5, 0.55, -2.25));
                assert!((yaw - 0.3).abs() < 1e-6 && (pitch + 0.2).abs() < 1e-6);
                assert!(crouch);
            }
            other => panic!("unexpected {other:?}"),
        }

        // Legacy peers that never send `crouch` must decode as standing.
        let legacy_state: C2S = serde_json::from_str(
            r#"{"t":"state","x":1.0,"y":0.0,"z":2.0,"yaw":0.0,"pitch":0.0}"#,
        )
        .unwrap();
        match legacy_state {
            C2S::State { crouch, .. } => assert!(!crouch),
            other => panic!("unexpected {other:?}"),
        }

        let snap = PlayerSnap {
            id: 2,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            score: 10,
            kills: 0,
            headshots: 0,
            shots: 1,
            hits: 0,
            damage: 0,
            streak: 0,
            best_streak: 0,
            hp: 100,
            alive: true,
            crouch: true,
            respawn_ms: 0,
            invuln_ms: 0,
        };
        let snap_json = serde_json::to_string(&snap).unwrap();
        let mut snap_obj: serde_json::Value = serde_json::from_str(&snap_json).unwrap();
        snap_obj.as_object_mut().unwrap().remove("crouch");
        let legacy_snap: PlayerSnap = serde_json::from_value(snap_obj).unwrap();
        assert!(!legacy_snap.crouch);
        let back: PlayerSnap = serde_json::from_str(&snap_json).unwrap();
        assert!(back.crouch);
    }
}
