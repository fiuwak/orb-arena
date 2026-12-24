use super::*;
use crate::app::{fmt_num, UiAction};
use crate::map::MapId;
use crate::save::CROSS_COLORS;
use crate::sim::{
    clamp_unlim_size, clamp_unlim_speed, mult_label, parse_mode_key, Mode, UNLIM_SIZES, UNLIM_SPEEDS,
};

/// Clickable map tile shared by solo setup and host setup.
fn map_tile(app: &mut App, c: &mut Gd<Control>, r: Rect2, id: MapId, compact: bool) {
    let selected = app.map_id == id;
    let hover = inside(r, app.mouse_pos);
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();
    let fill = if selected {
        ca(0.08, 0.13, 0.21, 0.96)
    } else if hover {
        ca(0.06, 0.09, 0.155, 0.93)
    } else {
        ca(0.03, 0.044, 0.078, 0.88)
    };
    c.draw_rect(r, fill);
    if selected {
        c.draw_rect(rect(r.position.x, r.position.y, r.size.x, 3.0), accent());
    }
    let bc = if selected {
        accent()
    } else if hover {
        ca(0.30, 0.88, 1.0, 0.62)
    } else {
        ca(0.5, 0.6, 0.78, 0.24)
    };
    c.draw_rect_ex(r, bc).filled(false).width(if selected { 2.0 } else { 1.0 }).antialiased(false).done();
    if selected {
        corner_ticks(c, r.grow(3.0), accent(), 10.0, 2.0);
    }
    let idx = id.id() + 1;
    let label = format!("КАРТА {:02}", idx);
    if compact {
        let dense = r.size.y < 76.0;
        let pad = if dense { 12.0 } else { 14.0 };
        let label_size = if dense { 9 } else { 10 };
        let label_y = r.position.y + if dense { 15.0 } else { 19.0 };
        text_l(
            c,
            &fm,
            r.position.x + pad,
            label_y,
            label_size,
            if selected { accent() } else { dim() },
            &label,
        );
        if selected {
            let lab = "ВЫБРАНО";
            let bsize = if dense { 8 } else { 9 };
            let tw = measure(&fm, bsize, lab) + 12.0;
            let bh = if dense { 16.0 } else { 18.0 };
            let tr = rect(r.position.x + r.size.x - tw - if dense { 8.0 } else { 10.0 }, r.position.y + 5.0, tw, bh);
            c.draw_rect(tr, ca(0.30, 0.88, 1.0, 0.16));
            c.draw_rect_ex(tr, ca(0.30, 0.88, 1.0, 0.6)).filled(false).width(1.0).antialiased(false).done();
            text_c(c, &fm, tr.position.x + tw * 0.5, tr.position.y + bh * 0.5, bsize, accent(), lab);
        }
        let name_size = if dense { 16 } else { 18 };
        let name_y = r.position.y + r.size.y - if dense { 27.0 } else { 29.0 };
        let name = truncate(&fh, name_size, id.name(), r.size.x - pad * 2.0);
        text_l(c, &fh, r.position.x + pad, name_y, name_size, if selected { accent() } else { text_col() }, &name);
        let desc_size = if dense { 10 } else { 12 };
        let desc_y = r.position.y + r.size.y - if dense { 8.0 } else { 9.0 };
        let desc_w = r.size.x - pad * 2.0;
        let d = truncate(&fb, desc_size, id.desc(), desc_w);
        text_l(c, &fb, r.position.x + pad, desc_y, desc_size, if selected { muted() } else { dim() }, &d);
    } else {
        text_l(c, &fm, r.position.x + 18.0, r.position.y + 25.0, 11, if selected { accent() } else { dim() }, &label);
        if selected {
            let lab = "ВЫБРАНО";
            let tw = measure(&fm, 10, lab) + 16.0;
            let tr = rect(r.position.x + r.size.x - tw - 14.0, r.position.y + 12.0, tw, 20.0);
            c.draw_rect(tr, ca(0.30, 0.88, 1.0, 0.16));
            c.draw_rect_ex(tr, ca(0.30, 0.88, 1.0, 0.6)).filled(false).width(1.0).antialiased(false).done();
            text_c(c, &fm, tr.position.x + tw * 0.5, tr.position.y + 10.0, 10, accent(), lab);
        }
        text_l(c, &fh, r.position.x + 18.0, r.position.y + 52.0, 23, if selected { accent() } else { text_col() }, id.name());
        let fb2 = fb.clone();
        let _ = text_wrap(c, &fb2, r.position.x + 18.0, r.position.y + 65.0, r.size.x - 36.0, 13, 16.5, if selected { muted() } else { dim() }, id.desc());
    }
    app.zones.push(Zone { rect: r, action: UiAction::SelectMap(id) });
}

// ================================================================== MAIN MENU

pub fn draw_main(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    draw_overlay(c, s, 0.34);
    side_shade(c, s, 760.0);
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0) + 16.0;
    let top = 46.0;

    draw_logo(c, v2(x0 + 46.0, top + 48.0), 46.0, app.time, accent());

    let ft = app.f_title.clone();
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();

    // title
    text_l(c, &ft, x0 + 110.0, top + 56.0, 76, text_col(), "ORB ARENA");
    c.draw_rect(rect(x0 + 112.0, top + 70.0, 360.0, 3.0), accent());
    c.draw_rect(rect(x0 + 482.0, top + 70.0, 42.0, 3.0), accent2());
    text_l(c, &fm, x0 + 114.0, top + 98.0, 15, muted(), "АИМ-ТРЕНАЖЁР  ·  PVP-ДУЭЛИ  ·  RUST + GODOT 4");

    // version chip top-right
    let cpu = truncate(&fm, 13, "RADMIN VPN READY  ·  v1.2  ·  5 КАРТ", 460.0);
    let cw = measure(&fm, 13, &cpu) + 26.0;
    let cr = rect(s.x - x0 - cw - 16.0, top + 24.0, cw, 30.0);
    c.draw_rect(cr, ca(0.04, 0.065, 0.11, 0.8));
    c.draw_rect_ex(cr, ca(0.30, 0.88, 1.0, 0.35)).filled(false).width(1.0).antialiased(false).done();
    c.draw_circle(v2(cr.position.x + 15.0, cr.position.y + 15.0), 4.0, green());
    text_l(c, &fm, cr.position.x + 26.0, cr.position.y + 20.0, 13, muted(), &cpu);

    // ---------------------------------------------------------- menu
    let menu_x = x0 + 6.0;
    let mut y = 248.0f32;
    let bw = 440.0;
    let bh = 56.0;
    let gap = 12.0;
    let items: [(&str, UiAction, Btn); 6] = [
        ("СОЛО-ТРЕНИРОВКА", UiAction::GotoSolo, Btn::Primary),
        ("СОЗДАТЬ ЛОББИ", UiAction::GotoHostSetup, Btn::Secondary),
        ("ПОДКЛЮЧИТЬСЯ", UiAction::GotoJoinSetup, Btn::Secondary),
        ("НАСТРОЙКИ", UiAction::GotoSettings, Btn::Secondary),
        ("РЕКОРДЫ", UiAction::GotoRecords, Btn::Secondary),
        ("ВЫХОД", UiAction::Quit, Btn::Ghost),
    ];
    for (i, (label, action, style)) in items.iter().enumerate() {
        let r = rect(menu_x, y, bw, bh);
        button(app, c, r, label, action.clone(), *style);
        // little index in the corner
        let idx = format!("{:02}", i + 1);
        text_l(c, &fm, r.position.x + r.size.x - 34.0, r.position.y + 18.0, 11, ca(0.7, 0.8, 0.95, 0.35), &idx);
        y += bh + gap;
    }

    // ---------------------------------------------------------- profile card
    let py = y + 18.0;
    let pr = rect(menu_x, py, bw, 112.0);
    panel(c, pr, accent(), 0.86);
    let nick = app.profile.name.clone();
    c.draw_circle(v2(pr.position.x + 52.0, pr.position.y + 56.0), 28.0, ca(0.30, 0.88, 1.0, 0.18));
    c.draw_circle(v2(pr.position.x + 52.0, pr.position.y + 56.0), 24.0, ca(0.08, 0.14, 0.24, 0.95));
    let initial: String = nick.chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_else(|| "?".to_string());
    text_c(c, &ft, pr.position.x + 52.0, pr.position.y + 55.0, 24, accent(), &initial);
    let fh2 = fh.clone();
    let shown = truncate(&fh2, 21, &nick, 250.0);
    text_l(c, &fh2, pr.position.x + 94.0, pr.position.y + 44.0, 21, text_col(), &shown);
    text_l(c, &fm, pr.position.x + 94.0, pr.position.y + 66.0, 12, dim(), "ПРОФИЛЬ ИГРОКА");
    let chips = [
        format!("{} см/360°", fmt_num(app.profile.cm360)),
        format!("{} DPI", fmt_num(app.profile.dpi)),
        format!("FOV {}", fmt_num(app.profile.fov)),
    ];
    let mut cx = pr.position.x + 94.0;
    for ch in chips.iter() {
        cx = chip(c, &fm, cx, pr.position.y + 88.0, 12, muted(), ch) + 8.0;
    }
    app.zones.push(Zone { rect: pr, action: UiAction::GotoSettings });

    // ---------------------------------------------------------- right cards
    let rw = 430.0;
    let rx = s.x - x0 - rw - 6.0;
    if rx > menu_x + bw + 40.0 {
        // controls
        let c1 = rect(rx, 248.0, rw, 286.0);
        panel(c, c1, accent(), 0.84);
        let fh3 = fh.clone();
        text_l(c, &fh3, c1.position.x + 26.0, c1.position.y + 40.0, 19, text_col(), "УПРАВЛЕНИЕ");
        c.draw_rect(rect(c1.position.x + 26.0, c1.position.y + 52.0, 46.0, 3.0), accent());
        let rows = [
            ("W A S D", "Перемещение"),
            ("МЫШЬ", "Прицеливание"),
            ("ПРОБЕЛ", "Прыжок"),
            ("ЛКМ", "Выстрел"),
            ("ESC", "Пауза / назад"),
            ("ENTER", "Чат в лобби"),
            ("F11", "Полный экран"),
        ];
        let mut ry = c1.position.y + 64.0;
        for (k, d) in rows.iter() {
            let kw = measure(&fm, 13, k).max(52.0) + 20.0;
            let kr = rect(c1.position.x + 26.0, ry, kw, 26.0);
            c.draw_rect(kr, ca(0.07, 0.11, 0.18, 0.95));
            c.draw_rect_ex(kr, ca(0.55, 0.65, 0.82, 0.4)).filled(false).width(1.0).antialiased(false).done();
            text_c(c, &fm, kr.position.x + kw * 0.5, ry + 13.0, 13, text_col(), k);
            text_l(c, &fb, c1.position.x + 26.0 + 120.0, ry + 18.0, 17, muted(), d);
            ry += 30.0;
        }

        // friends card
        let c2 = rect(rx, 550.0, rw, 288.0);
        panel(c, c2, gold(), 0.84);
        let fh4 = fh.clone();
        text_l(c, &fh4, c2.position.x + 26.0, c2.position.y + 40.0, 19, gold(), "ИГРА С ДРУЗЬЯМИ");
        c.draw_rect(rect(c2.position.x + 26.0, c2.position.y + 52.0, 46.0, 3.0), gold());
        let steps = [
            ("1", "Установите Radmin VPN и создайте сеть."),
            ("2", "Хост нажимает «Создать лобби» и сообщает свой IP из Radmin VPN."),
            ("3", "Друзья вводят IP хоста и порт 25565 — и вы в лобби!"),
            ("4", "Готовность, старт PvP-матча без ботов и общий рейтинг."),
        ];
        let mut sy = c2.position.y + 78.0;
        for (n, t) in steps.iter() {
            c.draw_circle(v2(c2.position.x + 42.0, sy + 2.0), 13.0, ca(0.66, 0.85, 1.0, 0.2));
            text_c(c, &fm, c2.position.x + 42.0, sy + 2.0, 13, gold(), n);
            let fb2 = fb.clone();
            let ny = text_wrap(c, &fb2, c2.position.x + 66.0, sy - 8.0, rw - 94.0, 15, 20.0, muted(), t);
            sy = ny + 17.0;
        }
        app.zones.push(Zone { rect: c2, action: UiAction::GotoHostSetup });
    }

    // bottom status line
    let f_bot = &fm;
    text_l(c, f_bot, x0 + 6.0, s.y - 24.0, 12, ca(0.55, 0.63, 0.78, 0.55), "ORB ARENA  ·  ЛОКАЛЬНЫЙ ПРОФИЛЬ: %APPDATA%\\OrbArena\\profile.json");
}

// ================================================================== SOLO

pub fn draw_solo(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    sub_header(app, c, s, "СОЛО-ТРЕНИРОВКА", "ВЫБЕРИТЕ РЕЖИМ И ДЛИТЕЛЬНОСТЬ", UiAction::GotoMain, "НАЗАД");
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0);
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();

    // ---------------------------------------------------------- modes: 2x2 cards + unlimited banner
    let start_y = 132.0;
    let card_w = 424.0;
    let gx = 32.0;
    let gy = 12.0;
    let banner_h = 76.0;
    let panel_h = 490.0;
    let card_h = (panel_h - banner_h - gy * 2.0) * 0.5;
    for (i, mode) in Mode::ALL.iter().take(4).enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let r = rect(x0 + col * (card_w + gx), start_y + row * (card_h + gy), card_w, card_h);
        let selected = app.mode == *mode;
        let hover = inside(r, app.mouse_pos);
        let colr = mode_color(*mode);
        let fill = if selected {
            ca(0.08, 0.13, 0.21, 0.95)
        } else if hover {
            ca(0.06, 0.09, 0.155, 0.93)
        } else {
            ca(0.03, 0.044, 0.078, 0.88)
        };
        c.draw_rect(r, fill);
        if selected {
            c.draw_rect(rect(r.position.x, r.position.y, r.size.x, 4.0), colr);
            c.draw_rect(rect(r.position.x, r.position.y, 5.0, r.size.y), colr);
        }
        let bc = if selected { colr } else if hover { ca(colr.r, colr.g, colr.b, 0.65) } else { ca(0.5, 0.6, 0.78, 0.24) };
        c.draw_rect_ex(r, bc).filled(false).width(if selected { 2.0 } else { 1.0 }).antialiased(false).done();
        if selected {
            corner_ticks(c, r.grow(3.0), colr, 14.0, 2.0);
        }
        // number
        text_l(c, &fm, r.position.x + 24.0, r.position.y + 30.0, 12, ca(colr.r, colr.g, colr.b, 0.85), &format!("РЕЖИМ {:02}", i + 1));
        if selected {
            let lab = "ВЫБРАНО";
            let tw = measure(&fb, 13, lab) + 16.0;
            let tr = rect(r.position.x + r.size.x - tw - 20.0, r.position.y + 16.0, tw, 24.0);
            c.draw_rect(tr, ca(colr.r, colr.g, colr.b, 0.18));
            c.draw_rect_ex(tr, ca(colr.r, colr.g, colr.b, 0.7)).filled(false).width(1.0).antialiased(false).done();
            text_c(c, &fb, tr.position.x + tw * 0.5, tr.position.y + 12.0, 13, colr, lab);
        }
        // name
        let fh_c = fh.clone();
        text_l(c, &fh_c, r.position.x + 24.0, r.position.y + 68.0, 30, if selected { colr } else { text_col() }, mode.name());
        // desc
        let fb_c = fb.clone();
        let _ = text_wrap(c, &fb_c, r.position.x + 24.0, r.position.y + 88.0, card_w - 48.0, 14, 18.0, muted(), mode.desc());
        // best score
        let best = app.best_for_mode(*mode, app.duration);
        let by = r.position.y + card_h - 38.0;
        c.draw_rect(rect(r.position.x + 24.0, by - 23.0, card_w - 48.0, 1.0), ca(0.5, 0.6, 0.78, 0.18));
        text_l(c, &fm, r.position.x + 24.0, by + 3.0, 11, dim(), &format!("ЛУЧШИЙ СЧЁТ · {} СЕК", app.duration));
        let btxt = match best {
            Some(b) => format!("{}", b),
            None => "—".to_string(),
        };
        let fh_d = fh.clone();
        text_r(c, &fh_d, r.position.x + card_w - 24.0, by, 24, if best.is_some() { gold() } else { dim() }, &btxt);
        app.zones.push(Zone { rect: r, action: UiAction::SelectMode(*mode) });
    }

    // unlimited mode banner (5th mode)
    let unlim = Mode::Unlimited;
    let ur = rect(x0, start_y + 2.0 * (card_h + gy), card_w * 2.0 + gx, banner_h);
    {
        let selected = app.mode == unlim;
        let hover = inside(ur, app.mouse_pos);
        let colr = mode_color(unlim);
        let fill = if selected {
            ca(0.09, 0.14, 0.22, 0.96)
        } else if hover {
            ca(0.06, 0.09, 0.155, 0.93)
        } else {
            ca(0.03, 0.044, 0.078, 0.88)
        };
        c.draw_rect(ur, fill);
        if selected {
            c.draw_rect(rect(ur.position.x, ur.position.y, ur.size.x, 4.0), colr);
            c.draw_rect(rect(ur.position.x, ur.position.y, 5.0, ur.size.y), colr);
        }
        let bc = if selected { colr } else if hover { ca(colr.r, colr.g, colr.b, 0.65) } else { ca(0.5, 0.6, 0.78, 0.24) };
        c.draw_rect_ex(ur, bc).filled(false).width(if selected { 2.0 } else { 1.0 }).antialiased(false).done();
        if selected {
            corner_ticks(c, ur.grow(3.0), colr, 14.0, 2.0);
        }
        let tag = if selected { "РЕЖИМ 05  ·  ВЫБРАНО" } else { "РЕЖИМ 05" };
        text_l(c, &fm, ur.position.x + 24.0, ur.position.y + 23.0, 11, ca(colr.r, colr.g, colr.b, 0.9), tag);
        text_l(c, &fh, ur.position.x + 24.0, ur.position.y + 56.0, 27, if selected { colr } else { text_col() }, unlim.name());
        let name_w = measure(&fh, 27, unlim.name());
        let desc_x = ur.position.x + 24.0 + name_w + 26.0;
        let desc_w = (ur.position.x + ur.size.x - 196.0) - desc_x;
        let fb_c = fb.clone();
        let _ = text_wrap(c, &fb_c, desc_x, ur.position.y + 26.0, desc_w.max(120.0), 13, 17.0, muted(), unlim.desc());
        let best = app.best_for_mode(unlim, app.duration);
        text_r(c, &fm, ur.position.x + ur.size.x - 24.0, ur.position.y + 25.0, 10, dim(), "ЛУЧШИЙ СЧЁТ · БЕЗ ЛИМИТА");
        let btxt = match best {
            Some(b) => format!("{}", b),
            None => "—".to_string(),
        };
        text_r(c, &fh, ur.position.x + ur.size.x - 24.0, ur.position.y + 53.0, 24, if best.is_some() { gold() } else { dim() }, &btxt);
        app.zones.push(Zone { rect: ur, action: UiAction::SelectMode(unlim) });
    }

    // ---------------------------------------------------------- right panel
    let px = x0 + card_w * 2.0 + gx + 32.0;
    let pw = s.x - px - x0;
    let pr = rect(px, start_y, pw, panel_h);
    let pcol = if app.mode.endless() { mode_color(app.mode) } else { accent() };
    panel(c, pr, pcol, 0.9);
    let ix = pr.position.x + 30.0;
    let iw = pr.size.x - 60.0;
    let top = pr.position.y;
    let y_best;

    if app.mode.endless() {
        let colr = mode_color(Mode::Unlimited);
        let mut y = top + 24.0;
        text_l(c, &fh, ix, y + 18.0, 21, text_col(), "РЕЖИМ БЕЗ ОГРАНИЧЕНИЙ");
        c.draw_rect(rect(ix, y + 28.0, 46.0, 3.0), colr);
        y += 48.0;
        let fb_c = fb.clone();
        let _ = text_wrap(
            c,
            &fb_c,
            ix,
            y,
            iw,
            13,
            17.0,
            muted(),
            "Матч без таймера: время идёт вверх, цели возрождаются бесконечно. Пауза → «Завершить матч» сохранит рекорд.",
        );
        // enemy speed
        let sel_sp = clamp_unlim_speed(app.profile.unlim_speed);
        let sel_sz = clamp_unlim_size(app.profile.unlim_size);
        text_l(c, &fh, ix, top + 126.0, 15, text_col(), "СКОРОСТЬ ВРАГОВ");
        text_r(c, &fh, ix + iw, top + 126.0, 15, colr, &mult_label(UNLIM_SPEEDS[sel_sp]));
        let sgap = 8.0;
        let sbw = (iw - sgap * (UNLIM_SPEEDS.len() - 1) as f32) / UNLIM_SPEEDS.len() as f32;
        for (i, m) in UNLIM_SPEEDS.iter().enumerate() {
            let r = rect(ix + i as f32 * (sbw + sgap), top + 136.0, sbw, 38.0);
            button(app, c, r, &mult_label(*m), UiAction::SelectUnlimSpeed(i), if i == sel_sp { Btn::Primary } else { Btn::Secondary });
        }
        text_l(c, &fm, ix, top + 190.0, 11, dim(), "Множитель скорости перемещения целей");
        // enemy size
        text_l(c, &fh, ix, top + 216.0, 15, text_col(), "РАЗМЕР ВРАГОВ");
        text_r(c, &fh, ix + iw, top + 216.0, 15, colr, &mult_label(UNLIM_SIZES[sel_sz]));
        let zgap = 8.0;
        let zbw = (iw - zgap * (UNLIM_SIZES.len() - 1) as f32) / UNLIM_SIZES.len() as f32;
        for (i, m) in UNLIM_SIZES.iter().enumerate() {
            let r = rect(ix + i as f32 * (zbw + zgap), top + 226.0, zbw, 38.0);
            button(app, c, r, &mult_label(*m), UiAction::SelectUnlimSize(i), if i == sel_sz { Btn::Primary } else { Btn::Secondary });
        }
        text_l(c, &fm, ix, top + 280.0, 11, dim(), "Множитель модели, головы и зоны поражения");
        c.draw_rect(rect(ix, top + 294.0, iw, 1.0), ca(0.5, 0.6, 0.78, 0.2));
        text_l(c, &fm, ix, top + 312.0, 12, muted(), "ТЕЛО +20  ·  ГОЛОВА +60  ·  УСТРАНЕНИЕ +50");
        text_l(c, &fm, ix, top + 332.0, 11, dim(), "ХИТБОКСЫ И МОДЕЛЬ РАСТУТ ВМЕСТЕ С РАЗМЕРОМ");
        y_best = top + 364.0;
    } else {
        let mut y = top + 24.0;
        text_l(c, &fh, ix, y + 18.0, 21, text_col(), "ДЛИТЕЛЬНОСТЬ МАТЧА");
        c.draw_rect(rect(ix, y + 30.0, 46.0, 3.0), accent());
        y += 42.0;
        let bw = (iw - 20.0) / 3.0;
        for (i, d) in [30u16, 60, 120].iter().enumerate() {
            let r = rect(ix + i as f32 * (bw + 10.0), y, bw, 48.0);
            let sel = app.duration == *d;
            button(app, c, r, &format!("{} СЕК", d), UiAction::SelectDuration(*d), if sel { Btn::Primary } else { Btn::Secondary });
        }
        y += 68.0;
        text_l(c, &fh, ix, y + 4.0, 21, text_col(), "ПРАВИЛА");
        c.draw_rect(rect(ix, y + 16.0, 46.0, 3.0), accent());
        y += 34.0;
        let rules = [
            ("ЦЕЛЬ", "Тело-капсула и крупная голова-шар. 100 HP."),
            ("ТЕЛО", "+20 урона. Пять попаданий в тело — устранение."),
            ("ГОЛОВА", "+60 урона. Два попадания в голову — устранение."),
            ("БОНУС", "+50 очков за устранение цели."),
            ("СЕРИЯ", "Каждое устранение повышает серию за матч."),
        ];
        for (k, v) in rules.iter() {
            let kr = rect(ix, y, 86.0, 26.0);
            c.draw_rect(kr, ca(0.30, 0.88, 1.0, 0.12));
            c.draw_rect_ex(kr, ca(0.30, 0.88, 1.0, 0.45)).filled(false).width(1.0).antialiased(false).done();
            text_c(c, &fm, kr.position.x + 43.0, y + 13.0, 12, accent(), k);
            text_l(c, &fb, ix + 102.0, y + 18.0, 16, muted(), v);
            y += 33.0;
        }
        y += 4.0;
        c.draw_rect(rect(ix, y, iw, 1.0), ca(0.5, 0.6, 0.78, 0.2));
        y += 26.0;
        y_best = y;
    }

    // best record summary line
    let eff_dur = if app.mode.endless() { 0 } else { app.duration };
    let best_entry = app
        .profile
        .records
        .iter()
        .filter(|r| r.mode == app.mode.key() && r.duration == eff_dur)
        .max_by_key(|r| r.score)
        .cloned();
    text_l(c, &fm, ix, y_best, 12, dim(), "ЛУЧШИЙ РЕЗУЛЬТАТ");
    match best_entry {
        Some(b) => {
            let txt = truncate(&fm, 14, &format!("{}  ·  {:.1}%  ·  {} УБ.", b.score, b.accuracy, b.kills), iw - 170.0);
            text_r(c, &fm, ix + iw, y_best, 14, gold(), &txt);
        }
        None => {
            text_r(c, &fb, ix + iw, y_best, 14, dim(), "Пока нет результата — установите первый!");
        }
    }
    // start button
    let br = rect(pr.position.x + 26.0, pr.position.y + pr.size.y - 100.0, pr.size.x - 52.0, 60.0);
    let start_label = if app.mode.endless() { "НАЧАТЬ БЕСКОНЕЧНЫЙ МАТЧ" } else { "НАЧАТЬ ТРЕНИРОВКУ" };
    button(app, c, br, start_label, UiAction::StartSolo, Btn::Primary);
    text_c(c, &fm, pr.position.x + pr.size.x * 0.5, br.position.y + 82.0, 12, dim(), "ENTER — СТАРТ  ·  ESC — НАЗАД");

    // map picker: 5 compact tiles in one row
    let map_head_y = 650.0;
    text_l(c, &fh, x0 + 2.0, map_head_y, 20, text_col(), "КАРТА");
    c.draw_rect(rect(x0 + 2.0, map_head_y + 8.0, 46.0, 3.0), accent());
    text_r(c, &fm, x0 + 1438.0, map_head_y - 4.0, 11, dim(), "ВЫБЕРИТЕ АРЕНУ  ·  ОДНА КАРТА ДЛЯ СОЛО И PVP-ЛОББИ");
    let mt_gap = 10.0;
    let mt_w = (1440.0 - mt_gap * 4.0) / 5.0;
    let mt_y = 670.0;
    let mt_h = 88.0;
    for (i, id) in MapId::ALL.iter().enumerate() {
        let r = rect(x0 + i as f32 * (mt_w + mt_gap), mt_y, mt_w, mt_h);
        map_tile(app, c, r, *id, true);
    }

    // bottom sensitivity strip
    let fh_s = &fm;
    text_l(c, fh_s, x0, 798.0, 13, dim(), &format!(
        "ЧУВСТВИТЕЛЬНОСТЬ: {} СМ/360°  ·  {} DPI  ·  FOV {}  ·  ИЗМЕНИТЬ В НАСТРОЙКАХ",
        fmt_num(app.profile.cm360), fmt_num(app.profile.dpi), fmt_num(app.profile.fov)
    ));
    text_l(c, fh_s, x0, s.y - 24.0, 12, ca(0.55, 0.63, 0.78, 0.55), "ORB ARENA  ·  WASD — ДВИЖЕНИЕ  ·  ПРОБЕЛ — ПРЫЖОК  ·  ЛКМ — ОГОНЬ");
}

// ================================================================== HOST SETUP

pub fn draw_host_setup(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    sub_header(app, c, s, "СОЗДАТЬ ЛОББИ", "ХОСТ  ·  RADMIN VPN", UiAction::GotoMain, "НАЗАД");
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0);
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();
    let top = 110.0;
    let ph = 772.0;

    // ---------------- left panel: lobby settings + map picker
    let lw = 760.0;
    let lr = rect(x0, top, lw, ph);
    panel(c, lr, accent(), 0.92);
    let ix = lr.position.x + 28.0;
    let iw = lw - 56.0;
    text_l(c, &fh, ix, top + 38.0, 20, text_col(), "НАСТРОЙКИ ЛОББИ");
    c.draw_rect(rect(ix, top + 50.0, 46.0, 3.0), accent());

    let name_r = rect(ix, top + 78.0, iw, 50.0);
    labeled_field(app, c, "ВАШ НИК", "", name_r, Focus::Name, "Введите ник");

    let port_r = rect(ix, top + 160.0, 180.0, 48.0);
    labeled_field(app, c, "ПОРТ", "", port_r, Focus::Port, "25565");
    let hint_x = ix + 200.0;
    let hint_w = ix + iw - hint_x;
    let hint_y = text_wrap(c, &fb, hint_x, top + 160.0, hint_w, 13, 18.0, muted(), "По умолчанию 25565. Друзья должны указать тот же порт.");
    text_wrap(c, &fb, hint_x, hint_y + 2.0, hint_w, 12, 17.0, dim(), "Порт должен быть свободен и разрешён в брандмауэре.");

    text_l(c, &fh, ix, top + 244.0, 20, text_col(), "ФОРМАТ МАТЧА");
    c.draw_rect(rect(ix, top + 254.0, 46.0, 3.0), accent2());
    let fr = rect(ix, top + 262.0, iw, 82.0);
    c.draw_rect(fr, ca(0.30, 0.55, 1.0, 0.08));
    c.draw_rect_ex(fr, ca(0.30, 0.55, 1.0, 0.38)).filled(false).width(1.0).antialiased(false).done();
    c.draw_rect(rect(fr.position.x, fr.position.y, 4.0, fr.size.y), accent2());
    let fb_fmt = fb.clone();
    text_l(c, &fh, ix + 18.0, top + 288.0, 18, accent2(), "PVP-ПЕРЕСТРЕЛКА  ·  БЕЗ БОТОВ");
    let _ = text_wrap(
        c,
        &fb_fmt,
        ix + 18.0,
        top + 312.0,
        iw - 36.0,
        13,
        17.0,
        muted(),
        "Только живые игроки: 100 HP, тело +20, голова +60. Возрождение через 1.6 с и 1 с защиты после спавна. Побеждает лучший счёт за отведённое время.",
    );

    text_l(c, &fh, ix, top + 378.0, 20, text_col(), "ДЛИТЕЛЬНОСТЬ");
    c.draw_rect(rect(ix, top + 390.0, 46.0, 3.0), accent());
    let dw = (iw - 20.0) / 3.0;
    for (i, d) in [30u16, 60, 120].iter().enumerate() {
        let r = rect(ix + i as f32 * (dw + 10.0), top + 398.0, dw, 46.0);
        button(app, c, r, &format!("{} СЕК", d), UiAction::SelectDuration(*d), if app.duration == *d { Btn::Primary } else { Btn::Secondary });
    }

    text_l(c, &fh, ix, top + 480.0, 20, text_col(), "КАРТА МАТЧА");
    c.draw_rect(rect(ix, top + 490.0, 46.0, 3.0), accent());
    text_r(c, &fm, ix + iw, top + 476.0, 11, dim(), "ВЫБОР ХОСТА  ·  ВИДЕН ВСЕМ В ЛОББИ");
    let mut y = top + 502.0;
    let row1_w = (iw - 16.0) / 3.0;
    let row2_w = (iw - 8.0) / 2.0;
    let dense_h = 62.0;
    for (i, id) in MapId::ALL.iter().enumerate() {
        let r = if i < 3 {
            rect(ix + i as f32 * (row1_w + 8.0), y, row1_w, dense_h)
        } else {
            rect(ix + (i - 3) as f32 * (row2_w + 8.0), y + dense_h + 8.0, row2_w, dense_h)
        };
        map_tile(app, c, r, *id, true);
    }
    y += dense_h * 2.0 + 8.0;

    let create_r = rect(ix, y + 14.0, iw, 58.0);
    button(app, c, create_r, "СОЗДАТЬ ЛОББИ", UiAction::CreateLobby, Btn::Primary);
    text_c(c, &fm, lr.position.x + lr.size.x * 0.5, top + 752.0, 12, dim(), "ВЫ ПЕРЕЙДЁТЕ В ЛОББИ, ГДЕ ДРУЗЬЯ СМОГУТ ПОДКЛЮЧИТЬСЯ");

    // ---------------- right panel: Radmin VPN address + steps
    let rx = x0 + 784.0;
    let rw = 1440.0 - 784.0;
    let rr = rect(rx, top, rw, ph);
    panel(c, rr, gold(), 0.92);
    let jx = rr.position.x + 28.0;
    let jw = rw - 56.0;
    text_l(c, &fh, jx, top + 38.0, 20, text_col(), "ВАШ IP В RADMIN VPN");
    c.draw_rect(rect(jx, top + 50.0, 46.0, 3.0), gold());
    text_l(c, &fb, jx, top + 78.0, 15, muted(), "Нажмите на адрес, чтобы скопировать его и отправить друзьям.");

    let mut iy = top + 96.0;
    let ips: Vec<(String, String)> = app.local_ips.clone();
    for (ip, adapter) in ips.iter().take(4) {
        let r = rect(jx, iy, jw, 54.0);
        let hover = inside(r, app.mouse_pos);
        c.draw_rect(r, if hover { ca(0.09, 0.13, 0.21, 0.96) } else { ca(0.05, 0.075, 0.12, 0.9) });
        c.draw_rect_ex(r, if hover { gold() } else { ca(0.66, 0.85, 1.0, 0.35) }).filled(false).width(if hover { 2.0 } else { 1.0 }).antialiased(false).done();
        c.draw_circle(v2(r.position.x + 28.0, iy + 27.0), 6.0, gold());
        text_l(c, &fm, r.position.x + 48.0, iy + 31.0, 21, text_col(), ip);
        let ad = truncate(&fb, 14, adapter, jw - 270.0);
        text_l(c, &fb, r.position.x + 48.0, iy + 47.0, 11, dim(), &ad);
        let btn_r = rect(r.position.x + r.size.x - 136.0, iy + 11.0, 122.0, 32.0);
        c.draw_rect(btn_r, ca(0.66, 0.85, 1.0, if hover { 0.95 } else { 0.16 }));
        c.draw_rect_ex(btn_r, ca(0.66, 0.85, 1.0, 0.7)).filled(false).width(1.0).antialiased(false).done();
        text_c(c, &fm, btn_r.position.x + 61.0, iy + 27.0, 12, if hover { dark_text() } else { gold() }, "КОПИРОВАТЬ");
        app.zones.push(Zone { rect: r, action: UiAction::CopyIp(ip.clone()) });
        iy += 60.0;
    }
    if ips.is_empty() {
        text_l(c, &fb, jx, iy + 14.0, 14, dim(), "Radmin VPN не обнаружен? Установите его и подключитесь к сети — адрес появится здесь.");
        iy += 28.0;
    } else if ips.len() == 1 {
        text_l(c, &fb, jx, iy + 8.0, 14, dim(), "Если Radmin VPN не обнаружен — установите его и подключитесь к сети.");
        iy += 26.0;
    }

    // steps
    let sy0 = iy + 22.0;
    c.draw_rect(rect(jx, sy0 - 14.0, jw, 1.0), ca(0.5, 0.6, 0.78, 0.22));
    text_l(c, &fh, jx, sy0 + 18.0, 20, text_col(), "КАК ИГРАТЬ С ДРУЗЬЯМИ");
    c.draw_rect(rect(jx, sy0 + 30.0, 46.0, 3.0), gold());
    let steps = [
        ("1", "Установите Radmin VPN всем участникам и создайте одну сеть (например, «OrbArena»)."),
        ("2", "Проверьте, что друзья видны в Radmin VPN и пингуются по IP (26.x.x.x)."),
        ("3", "Нажмите «Создать лобби» и отправьте друзьям свой IP из списка выше и порт (25565)."),
        ("4", "Друзья выбирают «Подключиться», вводят IP и порт, затем отмечают готовность."),
        ("5", "В лобби нажмите «Начать матч». Это PvP-перестрелка без ботов; после финиша можно вернуться в лобби и сыграть ещё."),
    ];
    let mut sy = sy0 + 48.0;
    for (n, t) in steps.iter() {
        c.draw_circle(v2(jx + 16.0, sy + 10.0), 14.0, ca(0.66, 0.85, 1.0, 0.18));
        text_c(c, &fm, jx + 16.0, sy + 10.0, 13, gold(), n);
        let fb2 = fb.clone();
        let ny = text_wrap(c, &fb2, jx + 42.0, sy - 2.0, jw - 46.0, 15, 21.0, muted(), t);
        sy = ny + 12.0;
    }
    let note = "Брандмауэр Windows: при первом запуске разрешите доступ к сети (частные сети).";
    let fb3 = fb.clone();
    let _ = text_wrap(c, &fb3, jx, (top + ph - 58.0).max(sy + 6.0), jw, 14, 19.0, ca(0.66, 0.85, 1.0, 0.85), note);
}

// ================================================================== JOIN SETUP

pub fn draw_join_setup(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    sub_header(app, c, s, "ПОДКЛЮЧИТЬСЯ К ЛОББИ", "ВВЕДИТЕ IP ХОСТА ИЗ RADMIN VPN", UiAction::GotoMain, "НАЗАД");
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();
    let pw = 720.0;
    let px = (s.x - pw) * 0.5;
    let top = 138.0;
    let ph = 640.0;
    let pr = rect(px, top, pw, ph);
    panel(c, pr, accent(), 0.93);
    let ix = px + 44.0;
    let iw = pw - 88.0;

    text_l(c, &fh, ix, top + 46.0, 22, text_col(), "АДРЕС ХОСТА");
    c.draw_rect(rect(ix, top + 58.0, 46.0, 3.0), accent());

    let ip_r = rect(ix, top + 118.0, iw, 56.0);
    labeled_field(app, c, "IP-АДРЕС ХОСТА В RADMIN VPN", "", ip_r, Focus::Ip, "например, 26.45.18.102");
    let port_r = rect(ix, top + 222.0, 180.0, 54.0);
    labeled_field(app, c, "ПОРТ", "", port_r, Focus::Port, "25565");
    text_l(c, &fb, ix + 204.0, top + 244.0, 15, muted(), "Порт по умолчанию: 25565");
    text_l(c, &fb, ix + 204.0, top + 266.0, 14, dim(), "Должен совпадать с портом, который указал хост.");

    let name_r = rect(ix, top + 324.0, iw, 54.0);
    labeled_field(app, c, "ВАШ НИК", "", name_r, Focus::Name, "Введите ник");

    let connecting = app.connecting;
    let join_r = rect(ix, top + 414.0, iw, 62.0);
    if connecting {
        let dots = ((app.time * 2.5) as i32 % 4) as usize;
        let lbl = format!("ПОДКЛЮЧЕНИЕ{}", ".".repeat(dots.max(1)));
        button(app, c, join_r, &lbl, UiAction::JoinLobby, Btn::Disabled);
        let cancel_r = rect(ix, top + 492.0, iw, 50.0);
        button(app, c, cancel_r, "ОТМЕНА", UiAction::LeaveLobby, Btn::Ghost);
        let addr = app.connect_addr.clone();
        text_c(c, &fm, px + pw * 0.5, top + 572.0, 13, muted(), &format!("ПОДКЛЮЧЕНИЕ К {}", addr.to_uppercase()));
    } else {
        button(app, c, join_r, "ПОДКЛЮЧИТЬСЯ", UiAction::JoinLobby, Btn::Primary);
        text_c(c, &fm, px + pw * 0.5, top + 508.0, 12, dim(), "ENTER — ПОДКЛЮЧИТЬСЯ  ·  ESC — НАЗАД");
        // tips
        c.draw_rect(rect(ix, top + 534.0, iw, 1.0), ca(0.5, 0.6, 0.78, 0.2));
        let tips = [
            "IP хоста: откройте Radmin VPN — адрес указан рядом с именем сети (начинается на 26.).",
            "Хост должен заранее нажать «Создать лобби» и быть в сети Radmin VPN вместе с вами.",
            "Если подключение не удаётся — проверьте порт и брандмауэр на компьютере хоста.",
        ];
        let mut ty = top + 552.0;
        for t in tips.iter() {
            c.draw_circle(v2(ix + 6.0, ty + 9.0), 3.0, accent());
            let fb2 = fb.clone();
            let ny = text_wrap(c, &fb2, ix + 22.0, ty, iw - 22.0, 14, 20.0, muted(), t);
            ty = ny + 6.0;
        }
    }
    let _ = fm;
}

// ================================================================== SETTINGS

pub fn draw_settings(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    sub_header(app, c, s, "НАСТРОЙКИ", "ЧУВСТВИТЕЛЬНОСТЬ В CM/360  ·  ПРИЦЕЛ  ·  FOV", UiAction::SettingsBack, "НАЗАД");
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0);
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();
    let top = 112.0;
    let ph = 772.0;

    // ---------------- left panel
    let lr = rect(x0, top, 736.0, ph);
    panel(c, lr, accent(), 0.93);
    let ix = lr.position.x + 30.0;
    let iw = lr.size.x - 60.0;

    text_l(c, &fh, ix, top + 34.0, 20, text_col(), "ПРОФИЛЬ И ЧУВСТВИТЕЛЬНОСТЬ");
    c.draw_rect(rect(ix, top + 46.0, 46.0, 3.0), accent());

    let name_r = rect(ix, top + 78.0, 380.0, 50.0);
    labeled_field(app, c, "ВАШ НИК", "", name_r, Focus::Name, "Введите ник");
    let fov_r = rect(ix + 396.0, top + 78.0, 130.0, 50.0);
    labeled_field(app, c, "FOV, ° (60–120)", "", fov_r, Focus::Fov, "95");

    text_l(c, &fh, ix, top + 166.0, 20, text_col(), "ЧУВСТВИТЕЛЬНОСТЬ");
    c.draw_rect(rect(ix, top + 178.0, 46.0, 3.0), accent());
    let cm_r = rect(ix, top + 214.0, 220.0, 50.0);
    labeled_field(app, c, "CM/360, СМ НА 360°", "", cm_r, Focus::Cm, "30");
    let dpi_r = rect(ix + 236.0, top + 214.0, 220.0, 50.0);
    labeled_field(app, c, "DPI МЫШИ", "", dpi_r, Focus::Dpi, "800");

    // live calculation (based on committed profile values)
    let cm = app.profile.cm360;
    let dpi = app.profile.dpi;
    let deg_cm = 360.0 / cm.max(1.0);
    let dpc = app.profile.deg_per_count();
    let counts = cm * dpi / 2.54;
    let fx = ix + 482.0;
    let bx = rect(fx, top + 176.0, ix + iw - fx, 112.0);
    c.draw_rect(bx, ca(0.30, 0.88, 1.0, 0.07));
    c.draw_rect_ex(bx, ca(0.30, 0.88, 1.0, 0.28)).filled(false).width(1.0).antialiased(false).done();
    text_l(c, &fm, bx.position.x + 14.0, bx.position.y + 24.0, 11, accent(), "РАСЧЁТ");
    text_l(c, &fm, bx.position.x + 14.0, bx.position.y + 48.0, 13, text_col(), &format!("1 СМ = {:.1}°", deg_cm));
    text_l(c, &fm, bx.position.x + 14.0, bx.position.y + 68.0, 13, text_col(), &format!("1 ИМПУЛЬС = {:.4}°", dpc));
    let cs = format!("360° = {:.0} ИМП.", counts);
    text_l(c, &fm, bx.position.x + 14.0, bx.position.y + 88.0, 13, muted(), &truncate(&fm, 13, &cs, bx.size.x - 24.0));
    text_l(c, &fm, bx.position.x + 14.0, bx.position.y + 104.0, 10, dim(), "ОБНОВЛЯЕТСЯ ПОСЛЕ ВВОДА");

    let fb_ = fb.clone();
    let mut ty = top + 296.0;
    let lines = [
        "cm/360 — путь мыши в сантиметрах для полного разворота на 360°. Это главная настройка чувствительности: она не зависит от DPI.".to_string(),
        format!("При {} см/360° и {} DPI один импульс мыши поворачивает прицел на {:.4}°. DPI влияет на пересчёт, но не меняет ощущение разворота.", fmt_num(cm), fmt_num(dpi), dpc),
        "Совет: узнайте свой cm/360 в любимой игре (CS2, Valorant, Apex) и введите то же значение — прицел будет привычным.".to_string(),
    ];
    for l in lines.iter() {
        ty = text_wrap(c, &fb_, ix, ty, iw, 15, 20.0, muted(), l) + 4.0;
    }

    // crosshair colours
    ty += 4.0;
    c.draw_rect(rect(ix, ty, iw, 1.0), ca(0.5, 0.6, 0.78, 0.2));
    ty += 18.0;
    text_l(c, &fh, ix, ty + 16.0, 20, text_col(), "ЦВЕТ ПРИЦЕЛА");
    ty += 28.0;
    let cols = CROSS_COLORS.len();
    let cw = (iw - 20.0) / 3.0;
    let ch = 48.0;
    for i in 0..cols {
        let col_i = (i % 3) as f32;
        let row = (i / 3) as f32;
        let r = rect(ix + col_i * (cw + 10.0), ty + row * (ch + 8.0), cw, ch);
        let (cr, cg, cb, name) = CROSS_COLORS[i];
        let scol = rgb(cr, cg, cb);
        let sel = app.profile.crosshair == i;
        let hover = inside(r, app.mouse_pos);
        c.draw_rect(r, if sel { ca(cr, cg, cb, 0.14) } else if hover { ca(0.08, 0.11, 0.18, 0.95) } else { ca(0.03, 0.045, 0.08, 0.88) });
        c.draw_rect_ex(r, if sel { scol } else if hover { ca(cr, cg, cb, 0.55) } else { ca(0.45, 0.55, 0.72, 0.25) }).filled(false).width(if sel { 2.0 } else { 1.0 }).antialiased(false).done();
        draw_crosshair(c, v2(r.position.x + 30.0, r.position.y + ch * 0.5), scol, 0.85, 0.0, 1.0);
        text_l(c, &fb, r.position.x + 56.0, r.position.y + 29.0, 15, if sel { text_col() } else { muted() }, name);
        if sel {
            c.draw_rect(rect(r.position.x, r.position.y + ch - 4.0, cw, 4.0), scol);
        }
        app.zones.push(Zone { rect: r, action: UiAction::SelectCrosshair(i) });
    }
    ty += ch * 2.0 + 8.0 + 24.0;

    // scale + fps
    text_l(c, &fh, ix, ty + 16.0, 20, text_col(), "МАСШТАБ ПРИЦЕЛА");
    ty += 26.0;
    let scales: [f32; 6] = [0.6, 0.8, 1.0, 1.2, 1.5, 1.8];
    let sw = (iw - 50.0) / 6.0;
    for (i, sc) in scales.iter().enumerate() {
        let r = rect(ix + i as f32 * (sw + 10.0), ty, sw, 40.0);
        let sel = (app.profile.crosshair_scale - *sc).abs() < 0.02;
        button(app, c, r, &format!("x{}", sc), UiAction::SelectScale(*sc), if sel { Btn::Primary } else { Btn::Secondary });
    }
    ty += 40.0 + 12.0;
    let fps_r = rect(ix, ty, iw, 42.0);
    let hover_fps = inside(fps_r, app.mouse_pos);
    c.draw_rect(fps_r, if hover_fps { ca(0.08, 0.11, 0.18, 0.92) } else { ca(0.03, 0.045, 0.08, 0.85) });
    c.draw_rect_ex(fps_r, ca(0.45, 0.55, 0.72, 0.25)).filled(false).width(1.0).antialiased(false).done();
    text_l(c, &fb, ix + 16.0, ty + 27.0, 16, text_col(), "Показывать FPS в матче");
    toggle_switch(app, c, rect(ix + iw - 78.0, ty + 7.0, 62.0, 28.0), app.profile.show_fps, UiAction::ToggleFps);

    // ---------------- right panel (preview + hints)
    let rx = x0 + 760.0;
    let rw = s.x - rx - x0;
    let rr = rect(rx, top, rw, ph);
    panel(c, rr, accent2(), 0.93);
    let jx = rr.position.x + 30.0;
    let jw = rr.size.x - 60.0;
    text_l(c, &fh, jx, top + 34.0, 20, text_col(), "ПРЕДПРОСМОТР ПРИЦЕЛА");
    c.draw_rect(rect(jx, top + 46.0, 46.0, 3.0), accent2());

    let pv = rect(jx, top + 66.0, jw, 260.0);
    draw_preview(app, c, pv, true);

    // summary chips
    let mut cx = jx;
    let chips = [
        format!("CM/360: {}", fmt_num(app.profile.cm360)),
        format!("DPI: {}", fmt_num(app.profile.dpi)),
        format!("FOV: {}", fmt_num(app.profile.fov)),
        format!("МАСШТАБ: x{}", fmt_num(app.profile.crosshair_scale)),
    ];
    for ch in chips.iter() {
        cx = chip(c, &fm, cx, pv.position.y + pv.size.y + 28.0, 14, accent(), ch) + 10.0;
    }

    let hy = pv.position.y + pv.size.y + 56.0;
    c.draw_rect(rect(jx, hy, jw, 1.0), ca(0.5, 0.6, 0.78, 0.2));
    text_l(c, &fh, jx, hy + 30.0, 20, text_col(), "КАК НАСТРОИТЬ ЧУВСТВИТЕЛЬНОСТЬ");
    c.draw_rect(rect(jx, hy + 38.0, 46.0, 3.0), accent2());
    let hints = [
        "CM/360 — путь мыши в см для разворота на 360°. 30 см/360° = 30 см по коврику на полный оборот.",
        "Одинаковый CM/360 на разном DPI даёт одинаковый разворот. DPI меняет лишь градусы на импульс сенсора.",
        "Меньше CM/360 — выше чувствительность. Больше CM/360 — точнее микрокоррекции на дальней дистанции.",
        "FOV (60–120°) меняет угол обзора, но не скорость поворота. Для арены оптимально 90–103°.",
        "Ник и настройки сохраняются автоматически при нажатии «Назад» или «Сохранить».",
    ];
    let mut y = hy + 62.0;
    for h in hints.iter() {
        c.draw_rect(rect(jx, y + 7.0, 4.0, 4.0), accent2());
        let fb2 = fb.clone();
        y = text_wrap(c, &fb2, jx + 16.0, y, jw - 16.0, 14, 19.0, muted(), h) + 7.0;
    }

    // buttons
    let by = top + ph - 84.0;
    let save_r = rect(jx, by, 260.0, 56.0);
    button(app, c, save_r, "СОХРАНИТЬ", UiAction::SaveSettings, Btn::Primary);
    let back_r = rect(jx + 276.0, by, 190.0, 56.0);
    button(app, c, back_r, "НАЗАД", UiAction::SettingsBack, Btn::Secondary);
    text_r(c, &fm, jx + jw, by + 28.0, 12, dim(), "ESC — СОХРАНИТЬ");
}

pub fn draw_preview(app: &App, c: &mut Gd<Control>, pv: Rect2, animated: bool) {
    // backdrop
    c.draw_rect(pv, ca(0.016, 0.028, 0.055, 0.98));
    // grid floor perspective lines
    let cx = pv.position.x + pv.size.x * 0.5;
    let cy = pv.position.y + pv.size.y * 0.5;
    let horizon = pv.position.y + pv.size.y * 0.42;
    for i in 0..7 {
        let t = i as f32 / 6.0;
        let y = horizon + (pv.position.y + pv.size.y - horizon) * t * t;
        c.draw_rect(rect(pv.position.x, y, pv.size.x, 1.0), ca(0.30, 0.88, 1.0, 0.05 + 0.07 * t));
    }
    for i in -6..=6 {
        let x_bottom = cx + i as f32 * pv.size.x * 0.13;
        let x_top = cx + i as f32 * pv.size.x * 0.035;
        let col = ca(0.30, 0.88, 1.0, 0.07);
        let steps = 8;
        for k in 0..steps {
            let t0 = k as f32 / steps as f32;
            let t1 = (k + 1) as f32 / steps as f32;
            let y0 = horizon + (pv.position.y + pv.size.y - horizon) * t0 * t0;
            let y1 = horizon + (pv.position.y + pv.size.y - horizon) * t1 * t1;
            let xa = x_top + (x_bottom - x_top) * t0 * t0;
            let xb = x_top + (x_bottom - x_top) * t1 * t1;
            c.draw_line(v2(xa, y0), v2(xb, y1), col);
        }
    }
    c.draw_rect(rect(pv.position.x, horizon, pv.size.x, 1.0), ca(0.30, 0.88, 1.0, 0.22));

    // fake enemy orbs (body + head)
    let t = if animated { app.time } else { 0.0 };
    let orbs: [(f32, f32, f32, (f32, f32, f32)); 3] = [
        (-pv.size.x * 0.27, pv.size.y * 0.02, 34.0, (0.30, 0.88, 1.0)),
        (pv.size.x * 0.26, -pv.size.y * 0.06, 28.0, (0.34, 0.62, 1.0)),
        (pv.size.x * 0.07, pv.size.y * 0.16, 22.0, (0.66, 0.85, 1.0)),
    ];
    for (i, (ox, oy, rad, col)) in orbs.iter().enumerate() {
        let drift = ((t * 0.9 + i as f32 * 1.7).sin()) * 10.0;
        let p = v2(cx + ox + drift, cy + oy + ((t * 1.3 + i as f32).cos()) * 5.0);
        let r = *rad;
        // body: tall capsule stretched from the floor up to the head
        let w = r * 1.04;
        let h = r * 1.85;
        let floor_y = p.y + r * 0.95;
        let top_y = floor_y - h;
        let half = w * 0.5;
        let fill = ca(col.0 * 0.55, col.1 * 0.55, col.2 * 0.58, 0.98);
        // capsule (rounded top and bottom)
        c.draw_circle(v2(p.x, top_y + half), half, fill);
        c.draw_circle(v2(p.x, floor_y - half), half, fill);
        c.draw_rect(rect(p.x - half, top_y + half, w, h - w), fill);
        // rim highlight along the left side
        c.draw_rect(rect(p.x - half * 0.60, top_y + half + 2.0, w * 0.20, h - w - 4.0), ca(col.0, col.1, col.2, 0.30));
        c.draw_circle(v2(p.x - half * 0.32, top_y + half * 0.72), half * 0.30, ca(col.0, col.1, col.2, 0.30));
        // head: large ball sitting on top of the body
        let hr = w * 0.32;
        let hp = v2(p.x, top_y - hr * 0.80);
        c.draw_circle(hp, hr + 1.6, ca(0.0, 0.0, 0.0, 0.55));
        c.draw_circle(hp, hr, ca(col.0, col.1, col.2, 0.98));
        c.draw_circle(hp + v2(-hr * 0.3, -hr * 0.3), hr * 0.32, ca(1.0, 1.0, 1.0, 0.7));
        // base ring on the floor
        c.draw_rect(rect(p.x - r * 0.9, floor_y + 2.0, r * 1.8, 2.0), ca(col.0, col.1, col.2, 0.5));
    }

    // crosshair
    let sc = app.profile.crosshair_scale;
    let pulse = if animated { ((app.time * 1.4).sin() * 0.5 + 0.5) * 0.35 } else { 0.0 };
    draw_crosshair(c, v2(cx, cy), crosshair_color(app), sc, pulse, 1.0);

    c.draw_rect_ex(pv, ca(0.55, 0.65, 0.85, 0.35)).filled(false).width(1.0).antialiased(false).done();
    corner_ticks(c, pv, ca(0.30, 0.88, 1.0, 0.8), 16.0, 2.0);
    text_l(c, &app.f_mono.clone(), pv.position.x + 12.0, pv.position.y + 20.0, 11, ca(0.6, 0.7, 0.85, 0.6), "ПРЕДПРОСМОТР  ·  FOV 1:1 НЕ УЧТЁН");
}

// ================================================================== RECORDS

pub fn draw_records(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    sub_header(app, c, s, "РЕКОРДЫ", "ЛИЧНАЯ СТАТИСТИКА", UiAction::GotoMain, "НАЗАД");
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0);
    let fh = app.f_head.clone();
    let fb = app.f_body.clone();
    let fm = app.f_mono.clone();
    let ft = app.f_title.clone();
    let recs = app.profile.records.clone();

    let n = recs.len();
    let best = recs.iter().map(|r| r.score).max().unwrap_or(0);
    let best_acc = recs.iter().filter(|r| r.kills > 0 || r.score > 0).map(|r| r.accuracy).fold(0.0f32, f32::max);
    let total_kills: u32 = recs.iter().map(|r| r.kills).sum();
    let cards = [
        ("МАТЧЕЙ СЫГРАНО", format!("{}", n), accent()),
        ("ЛУЧШИЙ СЧЁТ", if n > 0 { format!("{}", best) } else { "—".to_string() }, gold()),
        ("ЛУЧШАЯ ТОЧНОСТЬ", if n > 0 { format!("{:.1}%", best_acc) } else { "—".to_string() }, green()),
        ("ВСЕГО УБИЙСТВ", format!("{}", total_kills), accent2()),
    ];
    let gap = 18.0;
    let cw = (1440.0 - gap * 3.0) / 4.0;
    for (i, (label, val, colr)) in cards.iter().enumerate() {
        let r = rect(x0 + i as f32 * (cw + gap), 122.0, cw, 92.0);
        panel(c, r, *colr, 0.9);
        text_l(c, &fm, r.position.x + 24.0, r.position.y + 30.0, 12, dim(), label);
        text_l(c, &ft, r.position.x + 24.0, r.position.y + 72.0, 36, *colr, val);
        c.draw_rect(rect(r.position.x + r.size.x - 8.0, r.position.y, 4.0, r.size.y), ca(colr.r, colr.g, colr.b, 0.5));
    }

    let tr = rect(x0, 236.0, 1440.0, 600.0);
    panel(c, tr, accent(), 0.92);
    let ix = tr.position.x + 24.0;
    let iw = tr.size.x - 48.0;

    // table header
    let hy = tr.position.y + 20.0;
    let hr = rect(ix, hy, iw, 40.0);
    c.draw_rect(hr, ca(0.30, 0.88, 1.0, 0.08));
    c.draw_rect(rect(ix, hy + 40.0, iw, 1.0), ca(0.30, 0.88, 1.0, 0.35));
    text_l(c, &fm, ix + 14.0, hy + 26.0, 12, accent(), "#");
    text_l(c, &fm, ix + 56.0, hy + 26.0, 12, accent(), "РЕЖИМ / КАРТА");
    text_l(c, &fm, ix + 252.0, hy + 26.0, 12, accent(), "ДЛИТ.");
    text_r(c, &fm, ix + 492.0, hy + 20.0, 12, accent(), "СЧЁТ");
    text_r(c, &fm, ix + 616.0, hy + 20.0, 12, accent(), "ТОЧНОСТЬ");
    text_r(c, &fm, ix + 738.0, hy + 20.0, 12, accent(), "УБИЙСТВА");
    text_r(c, &fm, ix + 860.0, hy + 20.0, 12, accent(), "В ГОЛОВУ");
    text_l(c, &fm, ix + 900.0, hy + 26.0, 12, accent(), "ДАТА");
    text_l(c, &fm, ix + 1090.0, hy + 26.0, 12, accent(), "ТИП");

    if n == 0 {
        // empty state
        let cx = tr.position.x + tr.size.x * 0.5;
        let cy = tr.position.y + 300.0;
        draw_logo(c, v2(cx, cy - 64.0), 46.0, app.time, accent());
        text_c(c, &ft, cx, cy + 12.0, 34, text_col(), "РЕКОРДОВ ПОКА НЕТ");
        text_c(c, &fb, cx, cy + 52.0, 18, muted(), "Сыграйте соло-тренировку или онлайн-матч — результат появится здесь.");
        let r = rect(cx - 160.0, cy + 92.0, 320.0, 56.0);
        button(app, c, r, "К СОЛО-ТРЕНИРОВКЕ", UiAction::GotoSolo, Btn::Primary);
    } else {
        let max_rows = 14usize;
        let row_h = 35.0;
        let mut y = hy + 48.0;
        for (i, rec) in recs.iter().take(max_rows).enumerate() {
            let r = rect(ix, y, iw, row_h);
            if i == 0 {
                c.draw_rect(r, ca(0.66, 0.85, 1.0, 0.09));
                c.draw_rect(rect(ix, y, 3.0, row_h), gold());
            } else if i % 2 == 1 {
                c.draw_rect(r, ca(0.6, 0.7, 0.9, 0.035));
            }
            let cy = y + row_h * 0.5;
            let pcol = if i == 0 { gold() } else { muted() };
            let pnum = format!("{}", i + 1);
            text_l(c, &fm, ix + 14.0, cy + 5.0, 15, if i < 3 { pcol } else { dim() }, &pnum);
            let mode = parse_mode_key(&rec.mode);
            let mc = mode_color(mode);
            c.draw_circle(v2(ix + 62.0, cy), 4.0, mc);
            let fb2 = fb.clone();
            text_l(c, &fb2, ix + 74.0, cy - 1.0, 15, text_col(), mode.name());
            text_l(c, &fm, ix + 74.0, cy + 12.0, 10, dim(), MapId::from_id(rec.map).name());
            let dur_txt = if rec.duration == 0 { "БЕЗ ЛИМИТА".to_string() } else { format!("{} сек", rec.duration) };
            text_l(c, &fm, ix + 252.0, cy + 5.0, 13, muted(), &dur_txt);
            let fh2 = fh.clone();
            text_r(c, &fh2, ix + 492.0, cy, 19, if i == 0 { gold() } else { text_col() }, &format!("{}", rec.score));
            text_r(c, &fm, ix + 616.0, cy + 5.0, 14, if rec.accuracy >= 70.0 { green() } else { muted() }, &format!("{:.1}%", rec.accuracy));
            text_r(c, &fm, ix + 738.0, cy + 5.0, 14, muted(), &format!("{}", rec.kills));
            text_r(c, &fm, ix + 860.0, cy + 5.0, 14, muted(), &format!("{}", rec.headshots));
            text_l(c, &fm, ix + 900.0, cy + 5.0, 13, dim(), &rec.date);
            let (tl, tc) = if rec.online { (format!("ОНЛАЙН  {} МЕСТО", rec.place), accent2()) } else { ("СОЛО".to_string(), accent()) };
            let tw = measure(&fm, 11, &tl) + 18.0;
            let cr = rect(ix + 1090.0, cy - 11.0, tw, 22.0);
            c.draw_rect(cr, ca(tc.r, tc.g, tc.b, 0.14));
            c.draw_rect_ex(cr, ca(tc.r, tc.g, tc.b, 0.55)).filled(false).width(1.0).antialiased(false).done();
            text_c(c, &fm, cr.position.x + tw * 0.5, cy, 11, tc, &tl);
            c.draw_rect(rect(ix, y + row_h - 1.0, iw, 1.0), ca(0.5, 0.6, 0.78, 0.1));
            y += row_h;
        }
        if n > max_rows {
            text_r(c, &fm, ix + iw - 4.0, tr.position.y + tr.size.y - 22.0, 12, dim(), &format!("ПОКАЗАНЫ ПЕРВЫЕ {} ИЗ {}", max_rows, n));
        }
    }
    text_l(c, &fm, x0 + 4.0, 868.0, 12, dim(), "РЕКОРДЫ ХРАНЯТСЯ ЛОКАЛЬНО: %APPDATA%\\OrbArena\\profile.json  ·  СОРТИРОВКА ПО СЧЁТУ");
}
