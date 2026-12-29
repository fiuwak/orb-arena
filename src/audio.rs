use godot::builtin::PackedByteArray;
use godot::classes::audio_stream_wav::Format;
use godot::classes::{AudioStreamPlayer, AudioStreamWav, Control};
use godot::prelude::*;
use std::collections::HashMap;

const SR: f32 = 44100.0;
/// Global loudness trim (dB) applied on top of per-call volumes: everything is quiet.
const MASTER_TRIM_DB: f32 = -12.0;

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

struct Phase(f32);
impl Phase {
    fn sine(&mut self, freq: f32, dt: f32) -> f32 {
        self.0 += std::f32::consts::TAU * freq * dt;
        self.0.sin()
    }
}

fn to_bytes(samples: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 30000.0) as i16;
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}

fn make_wav(samples: &[f32]) -> Gd<AudioStreamWav> {
    let mut wav = AudioStreamWav::new_gd();
    wav.set_format(Format::FORMAT_16_BITS);
    wav.set_mix_rate(44100);
    wav.set_stereo(false);
    let bytes = to_bytes(samples);
    let arr = PackedByteArray::from(bytes.as_slice());
    wav.set_data(&arr);
    wav
}

// ------------------------------------------------------------------ synths
// All sounds are deliberately low-frequency ("bassy") and soft, with no bright highs.

fn synth_shoot() -> Vec<f32> {
    // Deep soft thump: low sine sweep + sub + low-passed noise puff.
    let dur = 0.22;
    let n = (SR * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut noise = Noise(0x1234_5678);
    let mut p1 = Phase(0.0);
    let mut p2 = Phase(0.0);
    let dt = 1.0 / SR;
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 * dt;
        let atk = (t / 0.004).min(1.0);
        let env = (-t * 16.0).exp();
        let f = 44.0 + 150.0 * (-t * 26.0).exp();
        let body = p1.sine(f, dt) * 0.62 + p2.sine(56.0, dt) * 0.30;
        lp += (noise.next() - lp) * 0.035;
        let puff = lp * 2.4 * (-t * 24.0).exp();
        out.push((body * env + puff) * atk);
    }
    out
}

fn synth_hit(head: bool) -> Vec<f32> {
    let dur = if head { 0.13 } else { 0.10 };
    let n = (SR * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut p1 = Phase(0.0);
    let mut p2 = Phase(0.0);
    let dt = 1.0 / SR;
    for i in 0..n {
        let t = i as f32 * dt;
        let atk = (t / 0.002).min(1.0);
        let s = if head {
            // Low-mid "tock": higher than the body thud, still bass-heavy.
            let f1 = 170.0 + 210.0 * (-t * 42.0).exp();
            let f2 = 110.0 + 90.0 * (-t * 30.0).exp();
            let e = (-t * 30.0).exp();
            (p1.sine(f1, dt) * 0.52 + p2.sine(f2, dt) * 0.34) * e
        } else {
            // Soft low thud.
            let f1 = 82.0 + 110.0 * (-t * 38.0).exp();
            let e = (-t * 40.0).exp();
            (p1.sine(f1, dt) * 0.60 + p2.sine(64.0, dt) * 0.28) * e
        };
        out.push(s * atk);
    }
    out
}

fn synth_kill() -> Vec<f32> {
    // Low descending boom.
    let dur = 0.46;
    let n = (SR * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut p1 = Phase(0.0);
    let mut p2 = Phase(0.0);
    let mut noise = Noise(0x9E37_79B9);
    let dt = 1.0 / SR;
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 * dt;
        let atk = (t / 0.005).min(1.0);
        let f1 = 92.0 + 120.0 * (-t * 9.0).exp();
        let f2 = 46.0 + 54.0 * (-t * 6.0).exp();
        let s1 = p1.sine(f1, dt) * 0.52 * (-t * 6.5).exp();
        let s2 = p2.sine(f2, dt) * 0.38 * (-t * 4.8).exp();
        lp += (noise.next() - lp) * 0.03;
        let thud = lp * 1.8 * (-t * 18.0).exp();
        out.push((s1 + s2 + thud) * atk);
    }
    out
}

fn synth_blip(freq: f32, dur: f32, decay: f32) -> Vec<f32> {
    let n = (SR * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut p = Phase(0.0);
    let mut sub = Phase(0.0);
    let dt = 1.0 / SR;
    for i in 0..n {
        let t = i as f32 * dt;
        let atk = (t / 0.003).min(1.0);
        let rel = ((dur - t) / 0.012).clamp(0.0, 1.0);
        out.push((p.sine(freq, dt) * 0.42 + sub.sine(freq * 0.5, dt) * 0.24) * atk * rel * (-t * decay).exp());
    }
    out
}

fn synth_click() -> Vec<f32> {
    let n = (SR * 0.045) as usize;
    let mut out = Vec::with_capacity(n);
    let mut p1 = Phase(0.0);
    let mut p2 = Phase(0.0);
    let dt = 1.0 / SR;
    for i in 0..n {
        let t = i as f32 * dt;
        let f = 150.0 + 60.0 * (-t * 80.0).exp();
        let s = p1.sine(f, dt) * 0.55 * (-t * 90.0).exp() + p2.sine(84.0, dt) * 0.30 * (-t * 75.0).exp();
        out.push(s);
    }
    out
}

fn synth_deny() -> Vec<f32> {
    let n = (SR * 0.16) as usize;
    let mut out = Vec::with_capacity(n);
    let mut p1 = Phase(0.0);
    let mut p2 = Phase(0.0);
    let dt = 1.0 / SR;
    for i in 0..n {
        let t = i as f32 * dt;
        let e = (-t * 15.0).exp();
        out.push((p1.sine(118.0, dt) * 0.45 + p2.sine(124.0, dt) * 0.34) * e);
    }
    out
}

fn synth_go() -> Vec<f32> {
    // Warm low two-tone "go" (F3 + C4 + sub).
    let n = (SR * 0.38) as usize;
    let mut out = Vec::with_capacity(n);
    let mut p1 = Phase(0.0);
    let mut p2 = Phase(0.0);
    let mut p3 = Phase(0.0);
    let dt = 1.0 / SR;
    for i in 0..n {
        let t = i as f32 * dt;
        let atk = (t / 0.006).min(1.0);
        let e = (-t * 6.0).exp();
        out.push((p1.sine(174.0, dt) * 0.42 + p2.sine(261.0, dt) * 0.24 + p3.sine(87.0, dt) * 0.20) * atk * e);
    }
    out
}

fn synth_respawn() -> Vec<f32> {
    let dur = 0.18;
    let n = (SR * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut p = Phase(0.0);
    let dt = 1.0 / SR;
    for i in 0..n {
        let t = i as f32 * dt;
        let f = 90.0 + 130.0 * (t / dur);
        let e = (1.0 - t / dur).max(0.0);
        out.push(p.sine(f, dt) * 0.42 * e);
    }
    out
}

pub struct AudioKit {
    streams: HashMap<&'static str, Gd<AudioStreamWav>>,
    players: Vec<Gd<AudioStreamPlayer>>,
    next: usize,
}

impl AudioKit {
    pub fn new() -> Self {
        let mut streams: HashMap<&'static str, Gd<AudioStreamWav>> = HashMap::new();
        streams.insert("shoot", make_wav(&synth_shoot()));
        streams.insert("hit", make_wav(&synth_hit(false)));
        streams.insert("head", make_wav(&synth_hit(true)));
        streams.insert("kill", make_wav(&synth_kill()));
        streams.insert("click", make_wav(&synth_click()));
        streams.insert("hover", make_wav(&synth_blip(140.0, 0.035, 85.0)));
        streams.insert("beep", make_wav(&synth_blip(196.0, 0.15, 7.5)));
        streams.insert("go", make_wav(&synth_go()));
        streams.insert("deny", make_wav(&synth_deny()));
        streams.insert("respawn", make_wav(&synth_respawn()));
        let mut players = Vec::new();
        for _ in 0..14 {
            let mut p = AudioStreamPlayer::new_alloc();
            p.set_volume_db(MASTER_TRIM_DB);
            players.push(p);
        }
        Self { streams, players, next: 0 }
    }

    pub fn attach(&self, parent: &mut Gd<Control>) {
        for p in &self.players {
            parent.add_child(p);
        }
    }

    pub fn stop_all(&mut self) {
        for player in &mut self.players {
            player.stop();
            player.set_stream(None::<&Gd<godot::classes::AudioStream>>);
        }
    }

    pub fn play(&mut self, key: &str, volume_db: f32, pitch: f32) {
        if self.players.is_empty() {
            return;
        }
        let Some(stream) = self.streams.get(key) else {
            return;
        };
        let stream = stream.clone();
        let idx = self.next % self.players.len();
        self.next = self.next.wrapping_add(1);
        let player = &mut self.players[idx];
        player.set_stream(Some(&stream));
        player.set_volume_db(volume_db + MASTER_TRIM_DB);
        player.set_pitch_scale(pitch);
        player.play();
    }
}
