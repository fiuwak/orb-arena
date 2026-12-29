use super::*;
use crate::app::UiAction;
use crate::sim::ResultRow;

// ================================================================== LOBBY

fn draw_avatar(c: &mut Gd<Control>, center: Vector2, r: f32, name: &str, col: Color, font: &Gd<Font>) {
    c.draw_circle(center, r, ca(col.r, col.g, col.b, 0.2));
    c.draw_circle(center, r - 3.0, ca(0.06, 0.10, 0.17, 0.98));
    let initial: String = name.chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_else(|| "?".to_string());
    let fs = (r * 0.95) as i32;
    text_c(c, font, center.x, center.y, fs, col, &initial);
}

fn wrap_chat(font: &Gd<Font>, size: i32, max_w: f32, text: &str) -> Vec<String> {
    wrap_lines(font, size, max_w, text)
}

pub fn draw_lobby(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    draw_overlay(c, s, 0.70);
    side_shade(c, s, 600.0);
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0);
    let ft = app.f_title.clone();
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();

    // ---------------------------------------------------------- header
    let mc = accent2();
    text_l(c, &ft, x0 + 2.0, 62.0, 44, text_col(), "ЛОББИ");
    let mut cx = x0 + 2.0 + measure(&ft, 44, "ЛОББИ") + 22.0;
    cx = chip(c, &fm, cx, 47.0, 13, mc, if app.hall.duel_host {"ДУЭЛЬ РЕАКЦИЙ"}else{"PVP  ·  БЕЗ БОТОВ"}) + 10.0;
    cx = chip(c, &fm, cx, 47.0, 13, accent(), &format!("{} СЕК", app.lobby_duration)) + 10.0;
    cx = chip(c, &fm, cx, 47.0, 13, gold(), &if app.hall.duel_host {"10 СИГНАЛОВ".into()}else{format!("КАРТА: {}", app.lobby_map.name())}) + 10.0;
    if app.in_online {
        let _ = chip(c, &fm, cx, 47.0, 13, green(), "СЕТЬ · RADMIN VPN");
    }
    // right side: host / role
    let hname = if app.is_host {
        format!("ХОСТ: {} (ВЫ)", app.profile.name)
    } else {
        format!("ХОСТ: {}", app.host_name)
    };
    text_r(c, &fm, x0 + 1440.0 - 60.0, 44.0, 14, muted(), &hname);
    let cnt = format!("ИГРОКОВ: {}", app.lobby_players.len());
    text_r(c, &fm, x0 + 1440.0 - 60.0, 64.0, 12, dim(), &cnt);
    draw_logo(c, v2(x0 + 1440.0 - 26.0, 50.0), 22.0, app.time, mc);
    c.draw_rect(rect(x0, 82.0, 1440.0, 1.0), ca(0.45, 0.55, 0.75, 0.28));
    c.draw_rect(rect(x0, 82.0, 90.0, 3.0), mc);

    // ---------------------------------------------------------- players panel
    let lx = x0;
    let ly = 98.0;
    let lw = 700.0;
    let lh = 690.0;
    let lr = rect(lx, ly, lw, lh);
    panel(c, lr, mc, 0.92);
    let px = lx + 24.0;
    let pw = lw - 48.0;
    text_l(c, &fh, px, ly + 38.0, 19, text_col(), "ИГРОКИ");
    c.draw_rect(rect(px, ly + 50.0, 46.0, 3.0), mc);
    let max=if app.hall.duel_host {2}else{17};
    text_r(c, &fm, px + pw, ly + 34.0, 12, dim(), &format!("{}/{max}  ·  МАКС {max}", app.lobby_players.len()));
    c.draw_rect(rect(px, ly + 62.0, pw, 1.0), ca(0.5, 0.6, 0.78, 0.18));

    let players = app.lobby_players.clone();
    let row_h = 56.0;
    let mut y = ly + 72.0;
    let my_id = app.my_id;
    let max_rows = 10usize;
    for (i, p) in players.iter().take(max_rows).enumerate() {
        let r = rect(px, y, pw, row_h - 6.0);
        let me = p.id == my_id;
        let colr = if p.is_host { gold() } else if p.ready { green() } else { accent() };
        c.draw_rect(r, if me { ca(0.09, 0.14, 0.23, 0.95) } else if i % 2 == 0 { ca(0.04, 0.06, 0.10, 0.75) } else { ca(0.03, 0.045, 0.08, 0.6) });
        if me {
            c.draw_rect(rect(r.position.x, r.position.y, 4.0, r.size.y), accent());
        }
        c.draw_rect_ex(r, if me { ca(0.30, 0.88, 1.0, 0.4) } else { ca(0.45, 0.55, 0.72, 0.14) })
            .filled(false)
            .width(1.0)
            .antialiased(false)
            .done();
        draw_avatar(c, v2(r.position.x + 30.0, r.position.y + 25.0), 18.0, &p.name, colr, &fh);
        let mut nx = r.position.x + 60.0;
        let nm = truncate(&fh, 20, &p.name, 300.0);
        text_l(c, &fh, nx, r.position.y + 32.0, 20, text_col(), &nm);
        nx += measure(&fh, 20, &nm) + 12.0;
        if p.is_host {
            nx = chip(c, &fm, nx, r.position.y + 25.0, 11, gold(), "ХОСТ") + 8.0;
        }
        if me {
            nx = chip(c, &fm, nx, r.position.y + 25.0, 11, accent(), "ВЫ") + 8.0;
        }
        let _ = nx;
        // status right
        let (st, sc) = if p.is_host {
            ("В ЛОББИ".to_string(), green())
        } else if p.ready {
            ("ГОТОВ".to_string(), green())
        } else {
            ("НЕ ГОТОВ".to_string(), muted())
        };
        let cw = measure(&fm, 12, &st) + 26.0;
        let cr = rect(r.position.x + r.size.x - cw - 12.0, r.position.y + 12.0, cw, 26.0);
        c.draw_rect(cr, ca(sc.r, sc.g, sc.b, 0.14));
        c.draw_rect_ex(cr, ca(sc.r, sc.g, sc.b, 0.55)).filled(false).width(1.0).antialiased(false).done();
        if !p.is_host && p.ready {
            c.draw_circle(v2(cr.position.x + 12.0, cr.position.y + 13.0), 3.5, sc);
        }
        text_c(c, &fm, cr.position.x + cw * 0.5 + if !p.is_host && p.ready { 5.0 } else { 0.0 }, cr.position.y + 13.0, 12, sc, &st);
        y += row_h;
    }
    // empty slots
    let shown = players.len().min(max_rows);
    let mut k = shown;
    let max_slots = if players.len() <= max_rows { 8usize } else { 0 };
    while k < max_slots {
        let r = rect(px, y, pw, row_h - 6.0);
        c.draw_rect_ex(r, ca(0.4, 0.5, 0.68, 0.13)).filled(false).width(1.0).antialiased(false).done();
        c.draw_circle(v2(r.position.x + 30.0, r.position.y + 25.0), 17.0, ca(0.4, 0.5, 0.68, 0.1));
        text_l(c, &fb, r.position.x + 60.0, r.position.y + 31.0, 16, ca(0.5, 0.58, 0.72, 0.45), "Свободный слот — пригласите друга по Radmin VPN");
        y += row_h;
        k += 1;
    }
    if players.len() > max_rows {
        text_l(c, &fm, px, y + 16.0, 12, dim(), &format!("И ещё {} игроков…", players.len() - max_rows));
    }
    // host address strip at the bottom of players panel
    let addr_y = ly + lh - 60.0;
    c.draw_rect(rect(px, addr_y - 12.0, pw, 1.0), ca(0.5, 0.6, 0.78, 0.18));
    if app.is_host {
        let ip = app.local_ips.first().map(|x| x.0.clone()).unwrap_or_else(|| "127.0.0.1".to_string());
        let port = app.port_buf.clone();
        text_l(c, &fm, px, addr_y + 16.0, 12, dim(), "АДРЕС ДЛЯ ДРУЗЕЙ (RADMIN VPN)");
        text_l(c, &fm, px, addr_y + 38.0, 18, gold(), &format!("{}:{}", ip, port));
        text_r(c, &fb, px + pw, addr_y + 34.0, 13, muted(), "Друзья вводят этот IP и порт в разделе «Подключиться»");
    } else {
        text_l(c, &fm, px, addr_y + 16.0, 12, dim(), "СОЕДИНЕНИЕ");
        text_l(c, &fm, px, addr_y + 38.0, 16, green(), &format!("ПОДКЛЮЧЕНО  ·  {}", app.connect_addr));
        text_r(c, &fb, px + pw, addr_y + 34.0, 13, muted(), &format!("ВАШ ID {}  ·  Отметьте готовность — хост начнёт матч", app.my_id));
    }

    // ---------------------------------------------------------- chat panel
    let rx = x0 + 724.0;
    let rw = 716.0;
    let rr = rect(rx, ly, rw, lh);
    panel(c, rr, accent(), 0.92);
    let jx = rx + 22.0;
    let jw = rw - 44.0;
    text_l(c, &fh, jx, ly + 38.0, 19, text_col(), "ЧАТ ЛОББИ");
    c.draw_rect(rect(jx, ly + 50.0, 46.0, 3.0), accent());
    let focus_chat = app.focus == Some(Focus::Chat);
    let hint = if focus_chat { "ВВОД СООБЩЕНИЯ  ·  ENTER — ОТПРАВИТЬ  ·  ESC — ВЫЙТИ ИЗ ВВОДА" } else { "ENTER — НАЧАТЬ ВВОД  ·  СООБЩЕНИЯ ВИДНЫ ВСЕМ" };
    text_r(c, &fm, jx + jw, ly + 34.0, 11, if focus_chat { accent() } else { dim() }, hint);
    c.draw_rect(rect(jx, ly + 62.0, jw, 1.0), ca(0.5, 0.6, 0.78, 0.18));

    // messages
    let area_top = ly + 76.0;
    let input_y = ly + lh - 62.0;
    let area_bottom = input_y - 12.0;
    let area_h = area_bottom - area_top;
    c.draw_rect(rect(jx, area_top, jw, area_h), ca(0.014, 0.024, 0.045, 0.65));
    c.draw_rect_ex(rect(jx, area_top, jw, area_h), ca(0.45, 0.55, 0.72, 0.18)).filled(false).width(1.0).antialiased(false).done();

    let logs = app.chat_log.clone();
    let line_h = 21.0;
    let max_w = jw - 28.0;
    let mut blocks: Vec<(Vec<String>, bool, usize, Color)> = Vec::new();
    for (i, m) in logs.iter().enumerate() {
        let full = if m.system {
            m.text.clone()
        } else {
            format!("{}: {}", m.from, m.text)
        };
        let lines = wrap_chat(&fb, 15, max_w, &full);
        let ncol = if m.system { 0 } else { m.from.chars().count() + 2 };
        let col = if m.system {
            ca(0.60, 0.74, 0.92, 0.82)
        } else {
            let cols = [accent(), accent2(), gold(), green()];
            cols[i % cols.len()]
        };
        blocks.push((lines, m.system, ncol, col));
    }
    // take from the end while fitting
    let mut total_h = 0.0f32;
    let mut start_idx = blocks.len();
    while start_idx > 0 {
        let b = &blocks[start_idx - 1];
        let h = b.0.len() as f32 * line_h + 8.0;
        if total_h + h > area_h - 14.0 && start_idx < blocks.len() {
            break;
        }
        total_h += h;
        start_idx -= 1;
    }
    let mut ty = area_bottom - total_h - 8.0;
    if blocks.is_empty() {
        text_c(c, &fb, jx + jw * 0.5, area_top + area_h * 0.5, 16, dim(), "Сообщений пока нет. Поздоровайтесь!");
    }
    for (lines, system, ncol, colr) in blocks.iter().skip(start_idx) {
        for (li, line) in lines.iter().enumerate() {
            if li == 0 && !system {
                // prefix length in characters on first line
                let n = (*ncol).min(line.chars().count());
                if n > 0 {
                    let prefix: String = line.chars().take(n).collect();
                    let rest: String = line.chars().skip(n).collect();
                    text_l(c, &fh, jx + 14.0, ty + 15.0, 15, *colr, &prefix);
                    let ox = measure(&fh, 15, &prefix);
                    text_l(c, &fb, jx + 14.0 + ox, ty + 15.0, 15, text_col(), &rest);
                } else {
                    text_l(c, &fb, jx + 14.0, ty + 15.0, 15, text_col(), line);
                }
            } else {
                let tc = if *system { ca(0.60, 0.74, 0.92, 0.82) } else { text_col() };
                text_l(c, &fb, jx + 14.0, ty + 15.0, 15, tc, line);
            }
            ty += line_h;
        }
        ty += 8.0;
    }

    // input row
    let send_w = 128.0;
    let field_r = rect(jx, input_y, jw - send_w - 10.0, 46.0);
    let val = app.chat_buf.clone();
    let caret_on = (app.time * 1.9) % 1.0 < 0.58;
    field_view(c, &fb, field_r, &val, "Сообщение…  (Enter — отправить)", focus_chat, caret_on);
    app.zones.push(Zone { rect: field_r, action: UiAction::Focus(Focus::Chat) });
    let send_r = rect(jx + jw - send_w, input_y, send_w, 46.0);
    button(app, c, send_r, "ОТПРАВИТЬ", UiAction::SendChat, if val.trim().is_empty() { Btn::Secondary } else { Btn::Primary });

    // ---------------------------------------------------------- bottom action bar
    let by = 808.0;
    if app.is_host {
        let total = app.lobby_players.len();
        let ready = app.lobby_players.iter().filter(|p| p.is_host || p.ready).count();
        let all_ready = ready == total && (!app.hall.duel_host || total==2);
        let status = if app.hall.duel_host && total<2 {
            "Ожидаем второго игрока…".to_string()
        }else if all_ready {
            format!("Все игроки готовы ({}/{}) — можно начинать!", ready, total)
        } else {
            format!("Готовы {}/{} игроков. Ожидаем остальных…", ready, total)
        };
        text_l(c, &fh, x0 + 4.0, by + 24.0, 18, if all_ready { green() } else { text_col() }, &status);
        text_l(c, &fb, x0 + 4.0, by + 50.0, 14, muted(), "Старт запустит обратный отсчёт 3 секунды для всех участников.");
        let leave_r = rect(x0 + 1440.0 - 514.0, by, 260.0, 58.0);
        button(app, c, leave_r, "РАСПУСТИТЬ ЛОББИ", UiAction::LeaveLobby, Btn::Danger);
        let start_r = rect(x0 + 1440.0 - 240.0, by, 240.0, 58.0);
        if all_ready {
            button(app, c, start_r, "НАЧАТЬ МАТЧ", UiAction::HostStart, Btn::Primary);
        } else {
            // still clickable (shows toast), but styled as secondary
            button(app, c, start_r, "НАЧАТЬ МАТЧ", UiAction::HostStart, Btn::Gold);
        }
    } else {
        let me = app.lobby_players.iter().find(|p| p.id == app.my_id);
        let ready = me.map(|p| p.ready).unwrap_or(false);
        let status = if ready {
            "Вы готовы. Ждём, пока хост начнёт матч…".to_string()
        } else {
            "Нажмите «Я готов», чтобы хост смог начать матч.".to_string()
        };
        text_l(c, &fh, x0 + 4.0, by + 24.0, 18, if ready { green() } else { text_col() }, &status);
        text_l(c, &fb, x0 + 4.0, by + 50.0, 14, muted(), "После старта вы автоматически окажетесь в игре. Не забудьте про ESC для паузы.");
        let leave_r = rect(x0 + 1440.0 - 514.0, by, 220.0, 58.0);
        button(app, c, leave_r, "ПОКИНУТЬ ЛОББИ", UiAction::LeaveLobby, Btn::Danger);
        let ready_r = rect(x0 + 1440.0 - 280.0, by, 280.0, 58.0);
        if ready {
            button(app, c, ready_r, "ОТМЕНИТЬ ГОТОВНОСТЬ", UiAction::LobbyReadyToggle, Btn::Gold);
        } else {
            button(app, c, ready_r, "Я ГОТОВ", UiAction::LobbyReadyToggle, Btn::Primary);
        }
    }

    // ---------------------------------------------------------- countdown overlay
    if let Some(cd) = app.countdown {
        app.zones.clear();
        let secs = cd.ceil().max(1.0) as i32;
        c.draw_rect(rect(0.0, 0.0, s.x, s.y), ca(0.010, 0.016, 0.035, 0.82));
        let cx = s.x * 0.5;
        let cy = s.y * 0.5;
        let pulse = 1.0 - (cd - cd.floor()).clamp(0.0, 1.0);
        c.draw_circle(v2(cx, cy - 10.0), 128.0 + pulse * 10.0, ca(mc.r, mc.g, mc.b, 0.08));
        c.draw_circle(v2(cx, cy - 10.0), 104.0, ca(0.03, 0.05, 0.09, 0.96));
        // ring
        for k in 0..3 {
            let rr = 104.0 - k as f32 * 2.0;
            c.draw_circle(v2(cx, cy - 10.0), rr, ca(mc.r, mc.g, mc.b, if k == 0 { 0.95 } else { 0.0 }));
        }
        c.draw_circle(v2(cx, cy - 10.0), 100.0, ca(0.03, 0.05, 0.09, 0.98));
        text_c(c, &ft, cx, cy - 10.0, 118 + (pulse * 10.0) as i32, mc, &format!("{}", secs));
        text_c(c, &fh, cx, cy - 158.0, 20, text_col(), "МАТЧ НАЧНЁТСЯ ЧЕРЕЗ");
        let subtitle=if app.hall.duel_host {"ДУЭЛЬ РЕАКЦИЙ  ·  10 СИГНАЛОВ".into()}else{format!("PVP  ·  {}  ·  {} СЕК  ·  БЕЗ БОТОВ", app.lobby_map.name(), app.lobby_duration)};
        text_c(c, &fm, cx, cy + 128.0, 16, muted(), &subtitle);
    }
}

// ================================================================== RESULTS

fn place_color(place: usize) -> Color {
    match place {
        1 => gold(),
        2 => rgb(0.82, 0.87, 0.95),
        3 => rgb(0.48, 0.72, 1.0),
        _ => dim(),
    }
}

pub fn draw_results(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    draw_overlay(c, s, 0.76);
    side_shade(c, s, 700.0);
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0);
    let ft = app.f_title.clone();
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();
    let mode = app.results_mode;
    let online = app.results_online;
    let mc = if online { accent2() } else { mode_color(mode) };
    let rows = app.results.clone();
    let my_id = app.my_id;
    let my_pos = rows.iter().position(|r| r.id == my_id);

    // ---------------------------------------------------------- header
    text_l(c, &ft, x0 + 2.0, 62.0, 44, text_col(), "РЕЗУЛЬТАТЫ МАТЧА");
    let mut cx = x0 + 2.0 + measure(&ft, 44, "РЕЗУЛЬТАТЫ МАТЧА") + 22.0;
    if online {
        cx = chip(c, &fm, cx, 47.0, 13, mc, "PVP  ·  БЕЗ БОТОВ") + 10.0;
    } else {
        cx = chip(c, &fm, cx, 47.0, 13, mc, &mode.name().to_uppercase()) + 10.0;
    }
    let limit_chip = if !online && mode.endless() {
        "БЕЗ ЛИМИТА".to_string()
    } else {
        format!("{} СЕК", app.results_duration)
    };
    cx = chip(c, &fm, cx, 47.0, 13, accent(), &limit_chip) + 10.0;
    cx = chip(c, &fm, cx, 47.0, 13, gold(), &format!("КАРТА: {}", app.results_map.name())) + 10.0;
    let _ = chip(c, &fm, cx, 47.0, 13, if online { accent2() } else { green() }, if online { "ОНЛАЙН-МАТЧ" } else { "СОЛО" });
    draw_logo(c, v2(x0 + 1440.0 - 26.0, 50.0), 22.0, app.time, mc);
    c.draw_rect(rect(x0, 82.0, 1440.0, 1.0), ca(0.45, 0.55, 0.75, 0.28));
    c.draw_rect(rect(x0, 82.0, 90.0, 3.0), mc);

    let solo_single = !app.results_online && rows.len() <= 1;

    if solo_single {
        // ---------------- hero layout for solo
        let me = rows.first().cloned();
        let r = rect(x0 + 200.0, 118.0, 1040.0, 520.0);
        panel(c, r, mc, 0.94);
        let cx = r.position.x + r.size.x * 0.5;
        text_c(c, &fm, cx, r.position.y + 44.0, 14, accent(), "МАТЧ ЗАВЕРШЁН  ·  ВАШ РЕЗУЛЬТАТ");
        if let Some(m) = &me {
            // big score
            c.draw_circle(v2(cx, r.position.y + 190.0), 128.0, ca(mc.r, mc.g, mc.b, 0.07));
            text_c(c, &fm, cx, r.position.y + 108.0, 14, dim(), "СЧЁТ");
            text_c(c, &ft, cx, r.position.y + 190.0, 112, gold(), &format!("{}", m.score));
            let limit_txt = if mode.endless() {
                "БЕЗ ЛИМИТА".to_string()
            } else {
                format!("{} СЕК", app.results_duration)
            };
            text_c(c, &fm, cx, r.position.y + 278.0, 14, muted(), &format!("{}  ·  {}  ·  {}", mode.name(), app.results_map.name(), limit_txt));
            // stat cards
            let stats: [(&str, String, Color); 4] = [
                ("УБИЙСТВА", format!("{}", m.kills), text_col()),
                ("ТОЧНОСТЬ", format!("{:.1}%", m.accuracy), green()),
                ("В ГОЛОВУ", format!("{}", m.headshots), accent()),
                ("ЛУЧШАЯ СЕРИЯ", format!("x{}", m.best_streak), gold()),
            ];
            let card_w = 228.0;
            let gap = 16.0;
            let total = card_w * 4.0 + gap * 3.0;
            let sx = cx - total * 0.5;
            for (i, (lab, val, colr)) in stats.iter().enumerate() {
                let cr = rect(sx + i as f32 * (card_w + gap), r.position.y + 312.0, card_w, 110.0);
                c.draw_rect(cr, ca(0.05, 0.075, 0.12, 0.9));
                c.draw_rect_ex(cr, ca(colr.r, colr.g, colr.b, 0.35)).filled(false).width(1.0).antialiased(false).done();
                c.draw_rect(rect(cr.position.x, cr.position.y, card_w, 3.0), ca(colr.r, colr.g, colr.b, 0.75));
                text_c(c, &fm, cr.position.x + card_w * 0.5, cr.position.y + 28.0, 12, dim(), lab);
                text_c(c, &fh, cr.position.x + card_w * 0.5, cr.position.y + 72.0, 32, *colr, val);
            }
            let extra = format!(
                "ВЫСТРЕЛОВ {}  ·  ПОПАДАНИЙ {}  ·  УРОНА {}  ·  В ГОЛОВУ {:.1}%",
                m.shots, m.hits, m.damage, m.hs_rate
            );
            text_c(c, &fm, cx, r.position.y + 456.0, 13, muted(), &extra);
        }
        text_c(c, &fb, cx, r.position.y + 492.0, 15, dim(), "Результат сохранён в вашем профиле рекордов.");
    } else {
        // ---------------- online leaderboard + summary
        // summary cards
        let me = my_pos.map(|i| rows[i].clone());
        let place_txt = my_pos.map(|i| format!("{}/{}", i + 1, rows.len())).unwrap_or_else(|| "—".to_string());
        let cards: [(&str, String, Color); 4] = [
            ("ВАШЕ МЕСТО", place_txt, if my_pos == Some(0) { gold() } else { accent() }),
            ("ВАШ СЧЁТ", me.as_ref().map(|m| format!("{}", m.score)).unwrap_or_else(|| "—".into()), gold()),
            ("ТОЧНОСТЬ", me.as_ref().map(|m| format!("{:.1}%", m.accuracy)).unwrap_or_else(|| "—".into()), green()),
            ("УБИЙСТВА / В ГОЛОВУ", me.as_ref().map(|m| format!("{} / {}", m.kills, m.headshots)).unwrap_or_else(|| "—".into()), accent2()),
        ];
        let gap = 18.0;
        let cw = (1440.0 - gap * 3.0) / 4.0;
        for (i, (lab, val, colr)) in cards.iter().enumerate() {
            let r = rect(x0 + i as f32 * (cw + gap), 98.0, cw, 84.0);
            panel(c, r, *colr, 0.9);
            text_l(c, &fm, r.position.x + 22.0, r.position.y + 27.0, 11, dim(), lab);
            text_l(c, &ft, r.position.x + 22.0, r.position.y + 66.0, 32, *colr, val);
            c.draw_rect(rect(r.position.x + r.size.x - 8.0, r.position.y, 4.0, r.size.y), ca(colr.r, colr.g, colr.b, 0.5));
        }

        let max_show = 12usize;
        let shown = rows.len().min(max_show);
        let row_h = 42.0;
        let table_h = 58.0 + shown as f32 * row_h + 14.0;
        let tr = rect(x0, 196.0, 1440.0, table_h);
        panel(c, tr, mc, 0.93);
        let ix = tr.position.x + 26.0;
        let iw = tr.size.x - 52.0;
        let hy = tr.position.y + 12.0;
        c.draw_rect(rect(ix, hy, iw, 36.0), ca(mc.r, mc.g, mc.b, 0.09));
        c.draw_rect(rect(ix, hy + 36.0, iw, 1.0), ca(mc.r, mc.g, mc.b, 0.4));
        let hc = ca(0.55, 0.86, 1.0, 0.95);
        text_l(c, &fm, ix + 12.0, hy + 24.0, 12, hc, "МЕСТО");
        text_l(c, &fm, ix + 92.0, hy + 24.0, 12, hc, "ИГРОК");
        text_r(c, &fm, ix + 590.0, hy + 18.0, 12, hc, "СЧЁТ");
        text_r(c, &fm, ix + 706.0, hy + 18.0, 12, hc, "УБИЙСТВА");
        text_r(c, &fm, ix + 820.0, hy + 18.0, 12, hc, "В ГОЛОВУ");
        text_r(c, &fm, ix + 950.0, hy + 18.0, 12, hc, "ТОЧНОСТЬ");
        text_r(c, &fm, ix + 1090.0, hy + 18.0, 12, hc, "УРОН");
        text_r(c, &fm, ix + 1210.0, hy + 18.0, 12, hc, "СЕРИЯ");
        text_r(c, &fm, ix + 1320.0, hy + 18.0, 12, hc, "В ГОЛОВУ %");

        let mut y = hy + 44.0;
        // if I'm outside top 12, show me after a separator at the end
        let mut display: Vec<(usize, &ResultRow)> = rows.iter().take(max_show).enumerate().collect();
        if let Some(p) = my_pos {
            if p >= max_show {
                display.push((p, &rows[p]));
            }
        }
        for (idx, (place0, row)) in display.iter().enumerate() {
            if idx == max_show && my_pos.map(|p| p >= max_show).unwrap_or(false) {
                c.draw_rect(rect(ix, y - 4.0, iw, 1.0), ca(0.5, 0.6, 0.78, 0.25));
                y += 6.0;
            }
            let place = *place0 + 1;
            let is_me = row.id == my_id;
            let r = rect(ix, y, iw, row_h - 4.0);
            let pc = place_color(place);
            if is_me {
                c.draw_rect(r, ca(0.30, 0.88, 1.0, 0.10));
                c.draw_rect(rect(ix, y, 4.0, r.size.y), accent());
                c.draw_rect_ex(r, ca(0.30, 0.88, 1.0, 0.45)).filled(false).width(1.0).antialiased(false).done();
            } else if idx % 2 == 1 {
                c.draw_rect(r, ca(0.6, 0.7, 0.9, 0.035));
            }
            let cy = y + (row_h - 4.0) * 0.5;
            // place badge
            let bx = ix + 12.0;
            if place <= 3 {
                c.draw_circle(v2(bx + 18.0, cy), 15.0, ca(pc.r, pc.g, pc.b, 0.2));
                c.draw_circle(v2(bx + 18.0, cy), 13.0, ca(pc.r, pc.g, pc.b, 0.9));
                text_c(c, &fm, bx + 18.0, cy, 15, dark_text(), &format!("{}", place));
            } else {
                c.draw_circle(v2(bx + 18.0, cy), 15.0, ca(0.4, 0.5, 0.68, 0.14));
                text_c(c, &fm, bx + 18.0, cy, 14, muted(), &format!("{}", place));
            }
            // name
            let name = truncate(&fh, 20, &row.name, 360.0);
            let ncol = if is_me { text_col() } else { text_col() };
            text_l(c, &fh, ix + 92.0, cy + 7.0, 20, ncol, &name);
            if is_me {
                let nw = measure(&fh, 20, &name);
                let _ = chip(c, &fm, ix + 92.0 + nw + 12.0, cy, 11, accent(), "ВЫ");
            } else if *place0 == 0 {
                let nw = measure(&fh, 20, &name);
                let _ = chip(c, &fm, ix + 92.0 + nw + 12.0, cy, 11, gold(), "ПОБЕДИТЕЛЬ");
            }
            let fh1 = fh.clone();
            text_r(c, &fh1, ix + 590.0, cy, 24, if place == 1 { gold() } else { text_col() }, &format!("{}", row.score));
            text_r(c, &fm, ix + 706.0, cy + 5.0, 15, muted(), &format!("{}", row.kills));
            text_r(c, &fm, ix + 820.0, cy + 5.0, 15, muted(), &format!("{}", row.headshots));
            text_r(c, &fm, ix + 950.0, cy + 5.0, 15, if row.accuracy >= 60.0 { green() } else { muted() }, &format!("{:.1}%", row.accuracy));
            text_r(c, &fm, ix + 1090.0, cy + 5.0, 15, muted(), &format!("{}", row.damage));
            text_r(c, &fm, ix + 1210.0, cy + 5.0, 15, muted(), &format!("x{}", row.best_streak));
            text_r(c, &fm, ix + 1320.0, cy + 5.0, 15, muted(), &format!("{:.1}%", row.hs_rate));
            y += row_h;
        }
        if rows.len() > max_show && my_pos.map(|p| p < max_show).unwrap_or(true) {
            text_r(c, &fm, ix + iw, tr.position.y + table_h - 4.0, 11, dim(), &format!("ПОКАЗАНЫ ЛУЧШИЕ {} ИЗ {}", max_show, rows.len()));
        }
    }

    // ---------------------------------------------------------- bottom bar
    let by = 824.0;
    if !app.results_online {
        let again_r = rect(x0 + 2.0, by, 300.0, 58.0);
        button(app, c, again_r, "ИГРАТЬ ЕЩЁ РАЗ", UiAction::ResultsAgain, Btn::Primary);
        let leave_r = rect(x0 + 318.0, by, 200.0, 58.0);
        button(app, c, leave_r, "В МЕНЮ", UiAction::ResultsLeave, Btn::Ghost);
        text_r(c, &fm, x0 + 1440.0 - 2.0, by + 29.0, 12, dim(), "ESC — ВЫЙТИ В МЕНЮ  ·  РЕЗУЛЬТАТ СОХРАНЁН В РЕКОРДАХ");
    } else if app.is_host {
        let lobby_r = rect(x0 + 2.0, by, 320.0, 58.0);
        button(app, c, lobby_r, "ВЕРНУТЬСЯ В ЛОББИ", UiAction::ResultsToLobby, Btn::Primary);
        let leave_r = rect(x0 + 338.0, by, 220.0, 58.0);
        button(app, c, leave_r, "ВЫЙТИ В МЕНЮ", UiAction::ResultsLeave, Btn::Ghost);
        text_r(c, &fm, x0 + 1440.0 - 2.0, by + 29.0, 12, dim(), "ВОЗВРАТ В ЛОББИ ВЕРНЁТ ВСЕХ ИГРОКОВ  ·  ESC — ВЫЙТИ");
    } else {
        let leave_r = rect(x0 + 2.0, by, 240.0, 58.0);
        button(app, c, leave_r, "ВЫЙТИ В МЕНЮ", UiAction::ResultsLeave, Btn::Ghost);
        text_r(c, &fm, x0 + 1440.0 - 2.0, by + 29.0, 13, muted(), "ХОСТ МОЖЕТ ВЕРНУТЬ ВСЕХ В ЛОББИ ДЛЯ СЛЕДУЮЩЕГО МАТЧА");
    }
}
