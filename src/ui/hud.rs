use super::*;
use crate::app::{FeedItem, Game, UiAction};
use crate::sim::{MAX_HP, PVP_RESPAWN_DELAY};

fn with_a(col: Color, a: f32) -> Color {
    Color::from_rgba(col.r, col.g, col.b, col.a * a.clamp(0.0, 1.0))
}

fn fmt_time(secs: f32) -> String {
    let t = secs.ceil().max(0.0) as i32;
    format!("{}:{:02}", t / 60, t % 60)
}

/// Shown timer: remaining match time, or elapsed time in the endless mode.
fn hud_time(g: &Game) -> f32 {
    if g.mode.endless() {
        g.elapsed
    } else {
        g.time_left
    }
}

pub fn draw_hud(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    let Some(g) = app.game.take() else { return };
    draw_hud_inner(app, c, s, &g);
    app.game = Some(g);
}

fn draw_hud_inner(app: &mut App, c: &mut Gd<Control>, s: Vector2, g: &Game) {
    let ft = app.f_title.clone();
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();
    let w = s.x;
    let h = s.y;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let paused = g.paused;
    let pre = g.pre_t > 0.0;
    let online = app.in_online;
    let mc = if online { accent2() } else { mode_color(g.mode) };

    let me = g.players.get(&app.my_id);
    let (score, kills, acc, heads, streak, shots) = match me {
        Some(p) => (p.stats.score, p.stats.kills, p.stats.accuracy(), p.stats.headshots, p.stats.streak, p.stats.shots),
        None => (0, 0, 0.0, 0, 0, 0),
    };
    let me_alive = me.map(|p| p.alive).unwrap_or(true);
    let my_hp = me.map(|p| p.hp).unwrap_or(MAX_HP);
    let my_respawn = me.map(|p| p.respawn).unwrap_or(0.0);
    let my_invuln = me.map(|p| p.invuln).unwrap_or(0.0);

    // ---------------------------------------------------------- timer (top center)
    let endless = g.mode.endless();
    let low = !endless && g.time_left <= 10.5 && g.time_left > 0.0;
    let tcol = if low {
        let p = ((g.time_left * 4.0).sin() * 0.5 + 0.5) as f32;
        red().lerp(text_col(), (p * 0.5) as f64)
    } else {
        text_col()
    };
    let tw_panel = 290.0;
    let tp = rect(cx - tw_panel * 0.5, 14.0, tw_panel, 80.0);
    c.draw_rect(tp, ca(0.018, 0.028, 0.055, 0.82));
    c.draw_rect_ex(tp, ca(0.45, 0.55, 0.75, 0.32)).filled(false).width(1.0).antialiased(false).done();
    c.draw_rect(rect(tp.position.x, tp.position.y, tw_panel, 3.0), if low { red() } else { mc });
    let mode_lab = if online {
        format!("PVP  ·  {}  ·  {} СЕК", app.map_id.name(), g.duration)
    } else if endless {
        format!("{}  ·  {}  ·  БЕЗ ЛИМИТА", g.mode.name(), app.map_id.name())
    } else {
        format!("{}  ·  {}  ·  {} СЕК", g.mode.name(), app.map_id.name(), g.duration)
    };
    text_c(c, &fm, cx, tp.position.y + 19.0, 11, ca(mc.r, mc.g, mc.b, 0.9), &mode_lab);
    text_c(c, &fm, cx, tp.position.y + 52.0, 36, tcol, &fmt_time(hud_time(g)));
    // time progress bar under timer (not shown in the endless mode)
    if !endless {
        let frac = (g.time_left / g.duration.max(1) as f32).clamp(0.0, 1.0);
        let bar = rect(cx - 90.0, tp.position.y + 86.0, 180.0, 4.0);
        c.draw_rect(bar, ca(0.45, 0.55, 0.75, 0.22));
        c.draw_rect(rect(bar.position.x, bar.position.y, 180.0 * frac, 4.0), if low { red() } else { mc });
    }

    // ---------------------------------------------------------- score (top left)
    let left_x = 26.0;
    let lr = rect(left_x, 16.0, 360.0, 92.0);
    c.draw_rect(lr, ca(0.018, 0.028, 0.055, 0.72));
    c.draw_rect(rect(lr.position.x, lr.position.y, 4.0, lr.size.y), accent());
    c.draw_rect_ex(lr, ca(0.45, 0.55, 0.75, 0.22)).filled(false).width(1.0).antialiased(false).done();
    text_l(c, &fm, lr.position.x + 18.0, lr.position.y + 24.0, 11, dim(), "СЧЁТ");
    text_l(c, &ft, lr.position.x + 18.0, lr.position.y + 74.0, 50, gold(), &format!("{}", score));
    // stats column
    let sx = lr.position.x + 172.0;
    let rows: [(&str, String, Color); 3] = [
        ("УБИЙСТВА", format!("{}", kills), text_col()),
        ("ТОЧНОСТЬ", format!("{:.1}%", acc), if acc >= 55.0 { green() } else { text_col() }),
        ("В ГОЛОВУ", format!("{}", heads), accent()),
    ];
    for (i, (lab, val, colr)) in rows.iter().enumerate() {
        let yy = lr.position.y + 22.0 + i as f32 * 24.0;
        text_l(c, &fm, sx, yy, 11, dim(), lab);
        text_r(c, &fm, lr.position.x + lr.size.x - 16.0, yy - 4.0, 15, *colr, val);
    }
    // health / respawn (online PvP)
    if online {
        let hr = rect(left_x, 114.0, 360.0, 54.0);
        c.draw_rect(hr, ca(0.018, 0.028, 0.055, 0.78));
        c.draw_rect_ex(hr, ca(0.45, 0.55, 0.75, 0.24)).filled(false).width(1.0).antialiased(false).done();
        let hcol = if !me_alive {
            red()
        } else if my_invuln > 0.0 {
            accent()
        } else if my_hp > 60 {
            green()
        } else if my_hp > 30 {
            gold()
        } else {
            red()
        };
        c.draw_rect(rect(hr.position.x, hr.position.y, 4.0, hr.size.y), hcol);
        if me_alive {
            text_l(c, &fm, hr.position.x + 16.0, hr.position.y + 22.0, 11, dim(), "ЗДОРОВЬЕ");
            let right_txt = if my_invuln > 0.0 {
                format!("ЗАЩИТА {:.1} С", my_invuln)
            } else {
                format!("{} / {} HP", my_hp.max(0), MAX_HP)
            };
            text_r(c, &fm, hr.position.x + hr.size.x - 14.0, hr.position.y + 18.0, 13, hcol, &right_txt);
            let frac = (my_hp as f32 / MAX_HP as f32).clamp(0.0, 1.0);
            c.draw_rect(rect(hr.position.x + 16.0, hr.position.y + 34.0, hr.size.x - 32.0, 7.0), ca(0.45, 0.55, 0.75, 0.22));
            c.draw_rect(rect(hr.position.x + 16.0, hr.position.y + 34.0, (hr.size.x - 32.0) * frac, 7.0), hcol);
        } else {
            text_l(c, &fm, hr.position.x + 16.0, hr.position.y + 22.0, 11, red(), "ВЫ УСТРАНЕНЫ");
            let t = my_respawn.max(0.0);
            text_r(c, &fm, hr.position.x + hr.size.x - 14.0, hr.position.y + 18.0, 13, gold(), &format!("ВОЗРОЖДЕНИЕ {:.1} С", t));
            let frac = 1.0 - (t / PVP_RESPAWN_DELAY).clamp(0.0, 1.0);
            c.draw_rect(rect(hr.position.x + 16.0, hr.position.y + 34.0, hr.size.x - 32.0, 7.0), ca(0.45, 0.55, 0.75, 0.22));
            c.draw_rect(rect(hr.position.x + 16.0, hr.position.y + 34.0, (hr.size.x - 32.0) * frac, 7.0), gold());
        }
    }
    if app.profile.show_fps {
        let fy = if online { 190.0 } else { 128.0 };
        text_l(c, &fm, left_x + 6.0, fy, 12, ca(0.55, 0.65, 0.82, 0.75), &format!("FPS {:.0}", app.fps));
    }
    // streak live indicator near score
    if streak >= 2 && g.streak_t <= 0.0 {
        let sy = if online { 196.0 } else { lr.position.y + 106.0 };
        let _ = chip(c, &fm, lr.position.x + 176.0, sy, 11, gold(), &format!("СЕРИЯ x{}", streak));
    }
    if app.profile.weapon.rust_active() && !paused && !pre && me_alive {
        let y = if online { 218.0 } else { 147.0 };
        let stance = match me {
            Some(p) if !p.grounded => "В ВОЗДУХЕ",
            Some(p) if p.crouch_amt > 0.5 => "ПРИСЕД",
            _ => "СТОЯ",
        };
        let burst = g.weapon.kick.burst_len();
        c.draw_rect(rect(left_x, y, 360.0, 32.0), ca(0.018, 0.028, 0.055, 0.78));
        text_l(c, &fm, left_x + 12.0, y + 21.0, 13, accent(), &format!("AK · RUST  /  {stance}"));
        let label = if burst == 0 { "ГОТОВ".to_owned() } else { format!("ОЧЕРЕДЬ  {burst}") };
        text_r(c, &fm, left_x + 346.0, y + 21.0, 13, text_col(), &label);
    }

    // ---------------------------------------------------------- online leaderboard (top right)
    if online {
        let mut list: Vec<(u32, String, i32, u32, bool, i32, bool, f32)> = g
            .players
            .values()
            .map(|p| {
                (
                    p.id,
                    p.name.clone(),
                    p.stats.score,
                    p.stats.kills,
                    p.id == app.my_id,
                    p.hp,
                    p.alive,
                    p.invuln,
                )
            })
            .collect();
        list.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.cmp(&a.3)).then(a.1.cmp(&b.1)));
        let n = list.len().min(8);
        let pw = 336.0;
        let row_h = 29.0;
        let ph = 36.0 + n as f32 * row_h + 8.0;
        let pr = rect(w - pw - 26.0, 16.0, pw, ph);
        c.draw_rect(pr, ca(0.018, 0.028, 0.055, 0.80));
        c.draw_rect_ex(pr, ca(0.45, 0.55, 0.75, 0.28)).filled(false).width(1.0).antialiased(false).done();
        c.draw_rect(rect(pr.position.x, pr.position.y, pw, 3.0), accent2());
        text_l(c, &fm, pr.position.x + 12.0, pr.position.y + 22.0, 11, dim(), "ТАБЛИЦА PVP");
        text_r(c, &fm, pr.position.x + pw - 12.0, pr.position.y + 16.0, 11, dim(), &format!("{} ИГР.  ·  СЧЁТ", g.players.len()));
        let mut y = pr.position.y + 36.0;
        for (i, (_, name, sc, _, is_me, hp, alive, invuln)) in list.iter().take(n).enumerate() {
            let row = rect(pr.position.x + 6.0, y - 2.0, pw - 12.0, 26.0);
            if *is_me {
                c.draw_rect(row, ca(0.30, 0.88, 1.0, 0.14));
                c.draw_rect(rect(row.position.x, row.position.y, 3.0, row.size.y), accent());
            }
            let pc = match i {
                0 => gold(),
                1 => rgb(0.82, 0.87, 0.95),
                2 => rgb(0.52, 0.76, 1.0),
                _ => dim(),
            };
            text_l(c, &fm, row.position.x + 8.0, y + 13.0, 12, pc, &format!("{}", i + 1));
            let nmcol = if !*alive {
                red()
            } else if *is_me {
                accent()
            } else {
                text_col()
            };
            let nm = truncate(&fb, 14, name, 166.0);
            text_l(c, &fb, row.position.x + 26.0, y + 13.0, 14, nmcol, &nm);
            text_r(c, &fm, row.position.x + row.size.x - 8.0, y + 8.0, 14, if *alive { if *is_me { accent() } else { text_col() } } else { dim() }, &format!("{}", sc));
            // compact health bar under the nickname
            let bx = row.position.x + 26.0;
            let bw = 158.0;
            c.draw_rect(rect(bx, y + 18.0, bw, 3.0), ca(0.45, 0.55, 0.75, 0.18));
            if *alive {
                let frac = (*hp as f32 / MAX_HP as f32).clamp(0.0, 1.0);
                let hc = if *invuln > 0.0 {
                    accent()
                } else if *hp > 60 {
                    green()
                } else if *hp > 30 {
                    gold()
                } else {
                    red()
                };
                c.draw_rect(rect(bx, y + 18.0, bw * frac, 3.0), hc);
            } else {
                c.draw_rect(rect(bx, y + 18.0, bw * 0.22, 3.0), ca(0.62, 0.80, 1.0, 0.45));
            }
            y += row_h;
        }
    }

    // ---------------------------------------------------------- crosshair + hitmarker
    let color = crosshair_color(app);
    let show_crosshair = !paused && (!online || me_alive);
    if show_crosshair {
        let a = if pre { 0.35 } else { 1.0 };
        let spread = app.profile.weapon.radius();
        if spread > 0.0 && !pre {
            let r = h * 0.5 * spread.to_radians().tan() / (app.aim.fov(app.profile.fov).to_radians() * 0.5).tan();
            if r > 3.0 {
                for i in 0..12 {
                    let (sn, cs) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                    c.draw_circle(v2(cx + cs*r, cy + sn*r), 1.0, with_a(color, 0.68));
                }
            }
        }
        draw_crosshair(c, v2(cx, cy), color, app.profile.crosshair_scale, g.shot_pulse, a);
        // hitmarker
        if g.hitmarker_t > 0.0 && !pre {
            let a = (g.hitmarker_t / 0.18).clamp(0.0, 1.0);
            let col = if g.hitmarker_head { gold() } else { rgb(1.0, 1.0, 1.0) };
            let sc = app.profile.crosshair_scale.max(0.9);
            let inner = 8.0 * sc + g.shot_pulse * 3.0;
            let outer = inner + 9.0 * sc;
            for (dx, dy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let a0 = v2(cx + dx * inner, cy + dy * inner);
                let a1 = v2(cx + dx * outer, cy + dy * outer);
                c.draw_line_ex(a0, a1, ca(0.0, 0.0, 0.0, 0.6 * a)).width(5.0).antialiased(true).done();
                c.draw_line_ex(a0, a1, with_a(col, a)).width(2.6).antialiased(true).done();
            }
        }
        // kill marker (red cross)
        if g.killmark_t > 0.0 && !pre {
            let k = (g.killmark_t / 0.55).clamp(0.0, 1.0);
            let a = (k * 1.6).clamp(0.0, 1.0);
            let grow = (1.0 - k) * 12.0;
            let inner = 12.0 + grow * 0.35;
            let outer = 26.0 + grow;
            for (dx, dy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let a0 = v2(cx + dx * inner, cy + dy * inner);
                let a1 = v2(cx + dx * outer, cy + dy * outer);
                c.draw_line_ex(a0, a1, ca(0.0, 0.0, 0.0, 0.55 * a)).width(6.0).antialiased(true).done();
                c.draw_line_ex(a0, a1, with_a(red(), a)).width(3.2).antialiased(true).done();
            }
        }
    }

    // ---------------------------------------------------------- streak banner (bottom center)
    if g.streak_t > 0.0 && g.streak_val >= 2 && !pre {
        let a = (g.streak_t / 0.35).clamp(0.0, 1.0);
        let pulse = 1.0 + (g.streak_t * 9.0).sin() * 0.03;
        let text = format!("СЕРИЯ  x{}", g.streak_val);
        let size = (46.0 * pulse) as i32;
        text_outline_c(c, &ft, cx, h - 148.0, size, with_a(gold(), a), ca(0.0, 0.0, 0.0, 0.7 * a), &text);
        let barw = 140.0;
        c.draw_rect(rect(cx - barw * 0.5, h - 112.0, barw, 4.0), ca(0.45, 0.55, 0.75, 0.3 * a));
        c.draw_rect(rect(cx - barw * 0.5, h - 112.0, barw * (g.streak_t / 1.8).clamp(0.0, 1.0), 4.0), with_a(gold(), a));
    }

    // ---------------------------------------------------------- feed (bottom left)
    draw_feed(c, &fb, &fm, g, h);

    // ---------------------------------------------------------- world popups
    if !paused && !pre {
        let cam = app.world.cam.clone();
        for p in &g.popups {
            if cam.is_position_behind(p.world) {
                continue;
            }
            let base = cam.unproject_position(p.world);
            let k = (p.t / p.life).clamp(0.0, 1.0);
            let a = if k < 0.12 {
                k / 0.12
            } else if k > 0.65 {
                ((1.0 - k) / 0.35).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let rise = k * 46.0;
            let size = if p.big { 27 } else { 20 };
            let col = with_a(tag_color(p.tag), a);
            let out = ca(0.0, 0.0, 0.0, 0.78 * a);
            let px = base.x + p.off.x;
            let py = base.y + p.off.y - rise;
            text_outline_c(c, &fh, px, py, size, col, out, &p.text);
        }
    }

    // ---------------------------------------------------------- respawn protection / death banner
    if online && !paused && !pre {
        if !me_alive {
            let bw = 500.0;
            let bh = 132.0;
            let br = rect(cx - bw * 0.5, cy - bh * 0.5, bw, bh);
            c.draw_rect(br, ca(0.03, 0.045, 0.08, 0.92));
            c.draw_rect_ex(br, ca(0.50, 0.72, 1.0, 0.55)).filled(false).width(1.5).antialiased(false).done();
            c.draw_rect(rect(br.position.x, br.position.y, bw, 3.0), red());
            text_c(c, &ft, cx, cy - 30.0, 38, red(), "ВЫ УСТРАНЕНЫ");
            text_c(c, &fm, cx, cy + 8.0, 15, gold(), &format!("ВОЗРОЖДЕНИЕ ЧЕРЕЗ {:.1} С", my_respawn.max(0.0)));
            let frac = 1.0 - (my_respawn.max(0.0) / PVP_RESPAWN_DELAY).clamp(0.0, 1.0);
            c.draw_rect(rect(cx - 180.0, cy + 34.0, 360.0, 8.0), ca(0.45, 0.55, 0.75, 0.24));
            c.draw_rect(rect(cx - 180.0, cy + 34.0, 360.0 * frac, 8.0), gold());
        } else if my_invuln > 0.0 {
            let txt = format!("ЗАЩИТА ПРИ РЕСПАВНЕ  {:.1} С", my_invuln);
            text_outline_c(c, &fm, cx, cy + 72.0, 14, accent(), ca(0.0, 0.0, 0.0, 0.65), &txt);
        }
    }

    // ---------------------------------------------------------- controls hint (first seconds)
    if !paused && !pre && g.elapsed < 7.0 && !online {
        let a = if g.elapsed < 5.5 { 1.0 } else { ((7.0 - g.elapsed) / 1.5).clamp(0.0, 1.0) };
        text_r(c, &fm, w - 28.0, h - 26.0, 12, ca(0.60, 0.68, 0.84, 0.7 * a), "WASD — ДВИЖЕНИЕ  ·  ПРОБЕЛ — ПРЫЖОК  ·  CTRL — ПРИСЕД  ·  ЛКМ — ОГОНЬ  ·  ПКМ — ПРИЦЕЛ  ·  ESC — ПАУЗА");
    }

    // ---------------------------------------------------------- pre-start banner
    if pre && !paused {
        c.draw_rect(rect(0.0, 0.0, w, h), ca(0.012, 0.02, 0.04, 0.42));
        let k = (1.4 - g.pre_t).clamp(0.0, 1.0);
        let a = (k / 0.2).clamp(0.0, 1.0);
        text_outline_c(c, &ft, cx, cy - 118.0, 60, with_a(text_col(), a), ca(0.0, 0.0, 0.0, 0.65), "ПРИГОТОВЬТЕСЬ");
        let sub = if online {
            format!("PVP  ·  {}  ·  {} СЕК  ·  БЕЗ БОТОВ", app.map_id.name(), g.duration)
        } else if g.mode.endless() {
            format!("{}  ·  {}  ·  БЕЗ ЛИМИТА", g.mode.name(), app.map_id.name())
        } else {
            format!("{}  ·  {}  ·  {} СЕК", g.mode.name(), app.map_id.name(), g.duration)
        };
        text_c(c, &fm, cx, cy - 68.0, 16, with_a(mc, a), &sub);
        // circle + number
        let num = g.pre_t.ceil().max(1.0) as i32;
        let frac = g.pre_t - g.pre_t.floor();
        c.draw_circle(v2(cx, cy + 14.0), 70.0 + (1.0 - frac) * 8.0, ca(mc.r, mc.g, mc.b, 0.10 * a));
        c.draw_circle(v2(cx, cy + 14.0), 62.0, ca(0.03, 0.05, 0.09, 0.94 * a));
        c.draw_circle(v2(cx, cy + 14.0), 62.0, ca(0.0, 0.0, 0.0, 0.0));
        c.draw_circle(v2(cx, cy + 14.0), 64.0, with_a(mc, a));
        c.draw_circle(v2(cx, cy + 14.0), 60.0, ca(0.025, 0.04, 0.075, a));
        text_outline_c(c, &ft, cx, cy + 12.0, 64, with_a(mc, a), ca(0.0, 0.0, 0.0, 0.6 * a), &format!("{}", num));
        let desc = if online {
            "Перестрелка игроков: тело +20, голова +60, 100 HP и возрождение через 1.6 с."
        } else {
            g.mode.desc()
        };
        text_c(c, &fb, cx, cy + 112.0, 18, with_a(muted(), a), desc);
        let hint = if online {
            "ПОСЛЕ СИГНАЛА — В БОЙ  ·  ТЕЛО +20  ·  ГОЛОВА +60  ·  100 HP"
        } else {
            "ЦЕЛИ ПОЯВЯТСЯ ПОСЛЕ СИГНАЛА  ·  ТЕЛО +20  ·  ГОЛОВА +60  ·  100 HP"
        };
        text_c(c, &fm, cx + 0.0, cy + 146.0, 12, with_a(dim(), a), hint);
    }

    // ---------------------------------------------------------- pause overlay
    if paused {
        c.draw_rect(rect(0.0, 0.0, w, h), ca(0.010, 0.018, 0.038, 0.80));
        let pw = 640.0;
        let ph = 560.0;
        let cx = cx - 290.0;
        let pr = rect(cx - pw * 0.5, cy - ph * 0.5, pw, ph);
        panel(c, pr, accent(), 0.96);
        let px = pr.position.x + 40.0;
        let iw = pw - 80.0;
        text_c(c, &ft, cx, pr.position.y + 58.0, 46, text_col(), "ПАУЗА");
        let sub = if online {
            format!("PVP  ·  {}  ·  {} СЕК  ·  ОНЛАЙН-МАТЧ", app.map_id.name(), g.duration)
        } else if g.mode.endless() {
            format!("{}  ·  {}  ·  БЕЗ ЛИМИТА  ·  СОЛО", g.mode.name(), app.map_id.name())
        } else {
            format!("{}  ·  {}  ·  {} СЕК  ·  СОЛО", g.mode.name(), app.map_id.name(), g.duration)
        };
        let sw = measure(&fm, 13, &sub) + 28.0;
        let sr = rect(cx - sw * 0.5, pr.position.y + 92.0, sw, 28.0);
        c.draw_rect(sr, ca(mc.r, mc.g, mc.b, 0.14));
        c.draw_rect_ex(sr, ca(mc.r, mc.g, mc.b, 0.5)).filled(false).width(1.0).antialiased(false).done();
        text_c(c, &fm, cx, sr.position.y + 14.0, 13, mc, &sub);

        // stats grid 2x2
        let stats: [(&str, String, Color); 4] = [
            ("СЧЁТ", format!("{}", score), gold()),
            ("УБИЙСТВА", format!("{}", kills), text_col()),
            ("ТОЧНОСТЬ", format!("{:.1}%", acc), green()),
            ("ВЫСТРЕЛОВ", format!("{}", shots), muted()),
        ];
        let gw = (iw - 14.0) * 0.5;
        for (i, (lab, val, colr)) in stats.iter().enumerate() {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let r = rect(px + col * (gw + 14.0), pr.position.y + 140.0 + row * 86.0, gw, 76.0);
            c.draw_rect(r, ca(0.045, 0.065, 0.105, 0.92));
            c.draw_rect_ex(r, ca(0.45, 0.55, 0.75, 0.22)).filled(false).width(1.0).antialiased(false).done();
            c.draw_rect(rect(r.position.x, r.position.y, 4.0, r.size.y), colr.clone());
            text_l(c, &fm, r.position.x + 20.0, r.position.y + 26.0, 11, dim(), lab);
            text_l(c, &fh, r.position.x + 20.0, r.position.y + 60.0, 28, *colr, val);
        }
        let note = if app.in_online {
            if app.is_host {
                "Вы хост: матч для остальных игроков продолжается, а вы можете вернуться в игру в любой момент."
            } else {
                "В онлайн-матче время не останавливается — другие игроки продолжают играть. Вернитесь в бой!"
            }
        } else if g.mode.endless() {
            "Бесконечный матч остановлен. «Завершить матч» сохранит счёт и статистику в рекордах, «Начать заново» запустит новый матч с теми же настройками."
        } else {
            "Соло-матч полностью остановлен: таймер и цели заморожены."
        };
        let fb2 = fb.clone();
        text_wrap(c, &fb2, px, pr.position.y + 328.0, iw, 14, 20.0, muted(), note);
        // buttons
        let resume_r = rect(px, pr.position.y + 398.0, iw, 56.0);
        button(app, c, resume_r, "ПРОДОЛЖИТЬ", UiAction::Resume, Btn::Primary);
        if !app.in_online {
            let bw = (iw - 14.0) * 0.5;
            let restart_r = rect(px, pr.position.y + 466.0, bw, 52.0);
            button(app, c, restart_r, "НАЧАТЬ ЗАНОВО", UiAction::RestartSolo, Btn::Secondary);
            let (finish_label, finish_act, finish_style) = if g.mode.endless() {
                ("ЗАВЕРШИТЬ МАТЧ", UiAction::FinishSolo, Btn::Primary)
            } else {
                ("ВЫЙТИ В МЕНЮ", UiAction::PauseLeave, Btn::Danger)
            };
            let leave_r = rect(px + bw + 14.0, pr.position.y + 466.0, bw, 52.0);
            button(app, c, leave_r, finish_label, finish_act, finish_style);
        } else {
            let bw = 280.0;
            let leave_r = rect(cx - bw * 0.5, pr.position.y + 466.0, bw, 52.0);
            button(app, c, leave_r, "ПОКИНУТЬ МАТЧ", UiAction::PauseLeave, Btn::Danger);
        }
        text_c(c, &fm, cx, pr.position.y + ph - 20.0, 11, dim(), "ESC — ПРОДОЛЖИТЬ");
        weapon_panel(app, c, pr.position.x + pw + 20.0, pr.position.y);
    }
}

pub(super) fn weapon_panel(app: &mut App, c: &mut Gd<Control>, x: f32, y: f32) {
    use crate::weapon::{Control as Edit, Kick, NAMES, NOTES, RUST_RPM};
    use crate::sim::Rng;
    use UiAction::Weapon;
    let fm = app.f_mono.clone();
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let cfg = app.profile.weapon;
    let recoil = app.recoil_tab;
    let on = cfg.enabled(recoil);
    let ink = if on { accent() } else { dim() };
    let pct = if recoil { cfg.strength[cfg.preset] } else { cfg.intensity };
    panel(c, rect(x, y, 560.0, 560.0), accent(), 0.98);
    let x = x + 28.0;
    text_l(c, &fm, x, y+34.0, 13, accent(), "ОРУЖИЕ  /  ТРЕНИРОВКА");
    text_r(c, &fm, x+504.0, y+34.0, 12, muted(), "АВТОСОХРАНЕНИЕ");
    for (i, title) in ["РАЗБРОС", "ОТДАЧА"].iter().enumerate() {
        let selected = recoil == (i == 1);
        let left = x + 258.0 * i as f32;
        button(app, c, rect(left, y+50.0, 246.0, 44.0), title, Weapon(Edit::Tab(i == 1)),
            if selected { Btn::Primary } else { Btn::Secondary });
        if cfg.enabled(i == 1) {
            c.draw_circle(v2(left+22.0, y+72.0), 4.0, if selected { dark_text() } else { accent() });
        }
    }
    text_l(c, &fh, x, y+138.0, 21, text_col(), if recoil { "Отдача камеры" } else { "Разброс пуль" });
    if recoil && cfg.rust_active() {
        text_l(c, &fm, x+210.0, y+136.0, 13, accent(), &format!("{RUST_RPM} ВЫСТР./МИН"));
    }
    let switch = rect(x+380.0, y+110.0, 124.0, 40.0);
    let fill = if on { ca(0.08,0.28,0.40,1.0) } else { ca(0.06,0.09,0.15,1.0) };
    c.draw_rect(switch, fill);
    c.draw_rect_ex(switch, if inside(switch, app.mouse_pos) { text_col() } else { ink }).filled(false).done();
    c.draw_circle(v2(x+if on {483.0} else {401.0}, y+130.0), 9.0, ink);
    text_c(c, &fm, x+if on {424.0} else {458.0}, y+130.0, 14, text_col(), if on { "ВКЛ" } else { "ВЫКЛ" });
    app.zones.push(Zone { rect: switch, action: Weapon(Edit::Switch) });

    let center = v2(x+393.0, y+254.0);
    let preview = rect(x+282.0, y+166.0, 222.0, 176.0);
    c.draw_rect(preview, ca(0.012,0.026,0.052,1.0));
    for i in -4..=4 {
        let d = i as f32*20.0;
        let line = ca(0.3,0.62,0.84,if i==0 {0.32} else {0.11});
        c.draw_rect(rect(center.x+d,center.y-84.0,1.0,168.0),line);
        c.draw_rect(rect(center.x-100.0,center.y+d,200.0,1.0),line);
    }
    if recoil && on {
        for (i, title) in NAMES.iter().enumerate() {
            button(app, c, rect(x, y+166.0+46.0*i as f32, 262.0, 38.0), title, Weapon(Edit::Choose(i)),
                if cfg.preset == i { Btn::Primary } else { Btn::Secondary });
        }
        // Paired samples use identical seeds so only posture changes between columns.
        // Preview randomness never advances the player's live sequence.
        let mut trace = |origin: Vector2, scale: f32, stance: f32, seed: u64, color: Color, dots: bool| {
            let mut rng = Rng::new(seed);
            let mut kick = Kick::default();
            let mut prev = None;
            for i in 0..12 {
                let dot = origin + v2(kick.side, -kick.rise) * scale;
                if let Some(p) = prev { c.draw_line(p, dot, color); }
                if dots {
                    c.draw_circle(dot, if i==0 {4.0} else {2.65}, if i==0 {text_col()} else {color});
                }
                prev = Some(dot);
                kick.push(cfg, stance, &mut rng);
                kick.advance(cfg.interval(), cfg);
            }
        };
        if cfg.rust_active() {
            for (dx, stance, tint) in [(-83.0, 0.0, accent()), (28.0, 1.0, green())] {
                let origin = center + v2(dx, 73.0);
                for seed in [11, 33, 54] {
                    trace(origin, 6.0, stance, seed, with_a(tint, 0.35), false);
                }
                trace(origin, 6.0, stance, 70, tint, true);
            }
            text_c(c, &fm, center.x-55.0, y+181.0, 12, accent(), "СТОЯ");
            text_c(c, &fm, center.x+55.0, y+181.0, 12, green(), "ПРИСЕД");
        } else {
            trace(center + v2(0.0,68.0), 7.6, 0.0, 70, accent(), true);
        }
    } else {
        let title = if !on { "БЕЗ ЭФФЕКТА".to_owned() } else { format!("РАДИУС  {:.2}°",cfg.radius()) };
        text_l(c,&fm,x,y+198.0,16,ink,&title);
        let detail = match (recoil,on) {
            (true,_) => "Камера остаётся на месте. Включите отдачу для выбора профиля.",
            (_,false) => "Каждый выстрел идёт в центр прицела. Отдача настраивается отдельно.",
            _ => "Точка попадания случайна внутри круга. Чем выше значение, тем шире круг.",
        };
        text_wrap(c,&fb,x,y+222.0,255.0,17,23.0,muted(),detail);
        if on {
            for i in 1..=64 {
                let (s,cos) = (i as f32 * 2.4).sin_cos();
                let r = (i as f32/64.0).sqrt()*cfg.radius()*31.0;
                c.draw_circle(center+v2(cos*r,s*r),2.1,accent());
            }
        }
        c.draw_circle(center,4.0,text_col());
    }
    let caption = if !on { "Параметры доступны после включения." }
        else if recoil { NOTES[cfg.preset] } else { "Пунктир у прицела показывает границу разброса." };
    text_l(c,&fb,x,y+369.0,16,muted(),caption);
    text_l(c,&fh,x,y+405.0,18,if on { text_col() } else { dim() },if recoil { "Сила профиля" } else { "Интенсивность" });
    text_r(c,&fm,x+504.0,y+405.0,18,ink,&format!("{pct}%"));
    let style = if on {Btn::Secondary} else {Btn::Disabled};
    for (off,label,delta) in [(0.0,"−",-5),(456.0,"+",5)] {
        let limit = (pct == 5 && delta < 0) || (pct == 200 && delta > 0);
        button(app,c,rect(x+off,y+417.0,48.0,38.0),label,Weapon(Edit::Adjust(delta)),if limit {Btn::Disabled} else {style});
    }
    c.draw_rect(rect(x+62.0,y+433.0,380.0,6.0),ca(0.15,0.22,0.31,1.0));
    let progress = 380.0*(pct as f32-5.0)/195.0;
    c.draw_rect(rect(x+62.0,y+433.0,progress,6.0),ink);
    c.draw_circle(v2(x+62.0+progress,y+436.0),6.5,ink);
    if on {
        for i in 1..=40 {
            let step = 380.0/39.0;
            let r = rect(x+62.0+(i as f32-1.5)*step,y+417.0,step,38.0);
            app.zones.push(Zone { rect:r,action:Weapon(Edit::Adjust(i*5-pct as i16)) });
        }
    }
    button(app,c,rect(x,y+469.0,504.0,36.0),"R   /   СБРОСИТЬ ДО 100%",Weapon(Edit::Reset),style);
    text_c(c,&fm,x+252.0,y+523.0,12,muted(),"TAB  ВКЛАДКА    ·    ПРОБЕЛ  ВКЛ / ВЫКЛ");
    text_c(c,&fm,x+252.0,y+542.0,12,muted(),"← →  СИЛА    ·    ↑ ↓  ПРОФИЛЬ");
}

fn draw_feed(c: &mut Gd<Control>, fb: &Gd<Font>, fm: &Gd<Font>, g: &Game, h: f32) {
    let items: Vec<&FeedItem> = g.feed.iter().collect();
    let mut y = h - 34.0;
    for it in items.iter().rev() {
        let a = if it.t < 0.2 {
            it.t / 0.2
        } else if it.t > 4.4 {
            ((5.0 - it.t) / 0.6).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let col = tag_color(it.tag);
        let txt = truncate(fb, 15, &it.text, 470.0);
        let tw = measure(fb, 15, &txt) + 34.0;
        let r = rect(26.0, y - 26.0, tw, 28.0);
        c.draw_rect(r, ca(0.015, 0.025, 0.05, 0.72 * a));
        c.draw_rect(rect(r.position.x, r.position.y, 3.0, r.size.y), with_a(col, a));
        text_l(c, fb, r.position.x + 16.0, y - 7.0, 15, with_a(col, a), &txt);
        let _ = fm;
        y -= 32.0;
    }
}
