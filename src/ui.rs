use crate::app::{App, Focus, Screen, Toast, UiAction, Zone, TAG_CYAN, TAG_GOLD, TAG_GREEN, TAG_MUTED, TAG_RED};
use crate::save::CROSS_COLORS;
use godot::classes::{Control, Font};
use godot::prelude::*;

mod hud;
mod hall;
mod lobby;
mod screens;

// ------------------------------------------------------------------ palette

pub fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::from_rgba(r, g, b, 1.0)
}
pub fn ca(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::from_rgba(r, g, b, a.clamp(0.0, 1.0))
}
// Blue-and-black visual language: every accent is a shade of electric blue,
// cyan or ice, while panels, overlays and backgrounds stay near-black navy.
pub fn accent() -> Color {
    rgb(0.30, 0.82, 1.0)
}
pub fn accent2() -> Color {
    rgb(0.30, 0.55, 1.0)
}
pub fn gold() -> Color {
    rgb(0.66, 0.85, 1.0)
}
pub fn text_col() -> Color {
    rgb(0.92, 0.96, 1.0)
}
pub fn muted() -> Color {
    rgb(0.58, 0.70, 0.88)
}
pub fn dim() -> Color {
    rgb(0.38, 0.48, 0.66)
}
pub fn green() -> Color {
    rgb(0.42, 0.92, 0.92)
}
pub fn red() -> Color {
    rgb(0.76, 0.87, 1.0)
}
/// Brightest icy blue reserved for the unlimited mode accents.
pub fn ice() -> Color {
    rgb(0.84, 0.94, 1.0)
}
pub fn dark_text() -> Color {
    rgb(0.010, 0.028, 0.060)
}
pub fn panel_bg() -> Color {
    ca(0.012, 0.022, 0.050, 0.94)
}
pub fn tag_color(tag: u8) -> Color {
    match tag {
        TAG_GOLD => gold(),
        TAG_RED => red(),
        TAG_MUTED => muted(),
        TAG_CYAN => accent(),
        TAG_GREEN => green(),
        _ => text_col(),
    }
}
pub fn mode_color(mode: crate::sim::Mode) -> Color {
    use crate::sim::Mode;
    match mode {
        Mode::Arena => accent(),
        Mode::Static => green(),
        Mode::Strafe => accent2(),
        Mode::Micro => gold(),
        Mode::Unlimited => ice(),
    }
}

// ------------------------------------------------------------------ primitives

pub fn v2(x: f32, y: f32) -> Vector2 {
    Vector2::new(x, y)
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect2 {
    Rect2::new(Vector2::new(x, y), Vector2::new(w, h))
}

pub fn inside(r: Rect2, p: Vector2) -> bool {
    p.x >= r.position.x && p.y >= r.position.y && p.x < r.position.x + r.size.x && p.y < r.position.y + r.size.y
}

pub fn measure(font: &Gd<Font>, size: i32, s: &str) -> f32 {
    font.get_string_size_ex(s).font_size(size).done().x
}

pub fn text_l(
    c: &mut Gd<Control>,
    font: &Gd<Font>,
    x: f32,
    baseline: f32,
    size: i32,
    color: Color,
    s: &str,
) {
    if s.is_empty() {
        return;
    }
    c.draw_string_ex(font, Vector2::new(x, baseline), s)
        .font_size(size)
        .modulate(color)
        .done();
}

/// Text centered horizontally around `cx`, vertically centered around `cy`.
pub fn text_c(
    c: &mut Gd<Control>,
    font: &Gd<Font>,
    cx: f32,
    cy: f32,
    size: i32,
    color: Color,
    s: &str,
) {
    if s.is_empty() {
        return;
    }
    let w = measure(font, size, s);
    let baseline = cy + size as f32 * 0.355;
    c.draw_string_ex(font, Vector2::new(cx - w * 0.5, baseline), s)
        .font_size(size)
        .modulate(color)
        .done();
}

/// Text right-aligned to `rx`, vertically centered around `cy`.
pub fn text_r(
    c: &mut Gd<Control>,
    font: &Gd<Font>,
    rx: f32,
    cy: f32,
    size: i32,
    color: Color,
    s: &str,
) {
    if s.is_empty() {
        return;
    }
    let w = measure(font, size, s);
    let baseline = cy + size as f32 * 0.355;
    c.draw_string_ex(font, Vector2::new(rx - w, baseline), s)
        .font_size(size)
        .modulate(color)
        .done();
}

pub fn text_outline_c(
    c: &mut Gd<Control>,
    font: &Gd<Font>,
    cx: f32,
    cy: f32,
    size: i32,
    color: Color,
    outline: Color,
    s: &str,
) {
    if s.is_empty() {
        return;
    }
    let w = measure(font, size, s);
    let baseline = cy + size as f32 * 0.355;
    c.draw_string_outline_ex(font, Vector2::new(cx - w * 0.5, baseline), s)
        .font_size(size)
        .modulate(outline)
        .done();
    c.draw_string_ex(font, Vector2::new(cx - w * 0.5, baseline), s)
        .font_size(size)
        .modulate(color)
        .done();
}

pub fn truncate(font: &Gd<Font>, size: i32, s: &str, max_w: f32) -> String {
    if measure(font, size, s) <= max_w {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() && measure(font, size, &format!("{}…", out)) > max_w {
        out.pop();
    }
    format!("{}…", out)
}

pub fn wrap_lines(font: &Gd<Font>, size: i32, max_w: f32, s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let cand = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{} {}", cur, word)
            };
            if measure(font, size, &cand) <= max_w || cur.is_empty() {
                cur = cand;
            } else {
                out.push(cur);
                cur = word.to_string();
            }
        }
        out.push(cur);
    }
    out
}

pub fn text_wrap(
    c: &mut Gd<Control>,
    font: &Gd<Font>,
    x: f32,
    y_top: f32,
    max_w: f32,
    size: i32,
    line_h: f32,
    color: Color,
    s: &str,
) -> f32 {
    let mut y = y_top;
    for line in wrap_lines(font, size, max_w, s) {
        text_l(c, font, x, y, size, color, &line);
        y += line_h;
    }
    y
}

pub fn corner_ticks(c: &mut Gd<Control>, r: Rect2, color: Color, len: f32, th: f32) {
    let p = r.position;
    let e = r.position + r.size;
    // top-left
    c.draw_rect(rect(p.x, p.y, len, th), color);
    c.draw_rect(rect(p.x, p.y, th, len), color);
    // top-right
    c.draw_rect(rect(e.x - len, p.y, len, th), color);
    c.draw_rect(rect(e.x - th, p.y, th, len), color);
    // bottom-left
    c.draw_rect(rect(p.x, e.y - th, len, th), color);
    c.draw_rect(rect(p.x, e.y - len, th, len), color);
    // bottom-right
    c.draw_rect(rect(e.x - len, e.y - th, len, th), color);
    c.draw_rect(rect(e.x - th, e.y - len, th, len), color);
}

pub fn panel(c: &mut Gd<Control>, r: Rect2, accent_col: Color, alpha: f32) {
    c.draw_rect(r, ca(0.030, 0.044, 0.078, alpha));
    c.draw_rect_ex(r, ca(accent_col.r, accent_col.g, accent_col.b, 0.22))
        .filled(false)
        .width(1.0)
        .antialiased(false)
        .done();
    c.draw_rect(rect(r.position.x, r.position.y, r.size.x, 2.0), ca(accent_col.r, accent_col.g, accent_col.b, 0.55));
    corner_ticks(c, r, ca(accent_col.r, accent_col.g, accent_col.b, 0.85), 16.0, 2.0);
}

pub fn chip(c: &mut Gd<Control>, font: &Gd<Font>, x: f32, cy: f32, size: i32, color: Color, label: &str) -> f32 {
    let w = measure(font, size, label) + 22.0;
    let h = size as f32 + 14.0;
    let r = rect(x, cy - h * 0.5, w, h);
    c.draw_rect(r, ca(color.r, color.g, color.b, 0.14));
    c.draw_rect_ex(r, ca(color.r, color.g, color.b, 0.55))
        .filled(false)
        .width(1.0)
        .antialiased(false)
        .done();
    text_c(c, font, x + w * 0.5, cy, size, color, label);
    x + w
}

pub fn draw_overlay(c: &mut Gd<Control>, s: Vector2, alpha: f32) {
    c.draw_rect(rect(0.0, 0.0, s.x, s.y), ca(0.016, 0.025, 0.050, alpha));
}

pub fn side_shade(c: &mut Gd<Control>, s: Vector2, width: f32) {
    let steps = 16;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let w = width / steps as f32;
        let a = 0.50 * (1.0 - t) * (1.0 - t);
        c.draw_rect(rect(i as f32 * w, 0.0, w + 1.0, s.y), ca(0.012, 0.020, 0.042, a));
    }
    // soft vignette top / bottom
    c.draw_rect(rect(0.0, 0.0, s.x, 110.0), ca(0.0, 0.0, 0.0, 0.22));
    c.draw_rect(rect(0.0, s.y - 90.0, s.x, 90.0), ca(0.0, 0.0, 0.0, 0.28));
}

// ------------------------------------------------------------------ buttons / inputs

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Disabled,
    Gold,
}

pub fn button(
    app: &mut App,
    c: &mut Gd<Control>,
    r: Rect2,
    label: &str,
    action: UiAction,
    style: Btn,
) {
    let hover = inside(r, app.mouse_pos) && style != Btn::Disabled;
    let (fill, border, tcol) = match style {
        Btn::Primary => {
            if hover {
                (ca(0.48, 0.94, 1.0, 1.0), ca(0.85, 0.98, 1.0, 1.0), dark_text())
            } else {
                (ca(0.26, 0.84, 1.0, 1.0), ca(0.50, 0.93, 1.0, 1.0), dark_text())
            }
        }
        Btn::Gold => {
            if hover {
                (ca(0.76, 0.91, 1.0, 1.0), ca(0.90, 0.97, 1.0, 1.0), dark_text())
            } else {
                (ca(0.58, 0.80, 1.0, 1.0), ca(0.76, 0.91, 1.0, 1.0), dark_text())
            }
        }
        Btn::Secondary => {
            if hover {
                (ca(0.10, 0.17, 0.28, 0.96), accent(), text_col())
            } else {
                (ca(0.055, 0.085, 0.145, 0.92), ca(0.30, 0.88, 1.0, 0.36), text_col())
            }
        }
        Btn::Ghost => {
            if hover {
                (ca(0.08, 0.12, 0.2, 0.8), ca(0.75, 0.82, 0.95, 0.6), text_col())
            } else {
                (ca(0.04, 0.06, 0.10, 0.55), ca(0.45, 0.55, 0.72, 0.35), muted())
            }
        }
        Btn::Danger => {
            if hover {
                (ca(0.30, 0.52, 1.0, 0.96), rgb(0.66, 0.82, 1.0), rgb(0.015, 0.04, 0.09))
            } else {
                (ca(0.025, 0.05, 0.12, 0.92), ca(0.46, 0.68, 1.0, 0.62), rgb(0.72, 0.86, 1.0))
            }
        }
        Btn::Disabled => (ca(0.05, 0.07, 0.10, 0.7), ca(0.35, 0.42, 0.55, 0.25), ca(0.5, 0.57, 0.68, 0.65)),
    };
    c.draw_rect(r, fill);
    c.draw_rect_ex(r, border)
        .filled(false)
        .width(if hover { 2.0 } else { 1.0 })
        .antialiased(false)
        .done();
    if hover {
        // accent bar on the left edge
        c.draw_rect(rect(r.position.x, r.position.y, 4.0, r.size.y), ca(1.0, 1.0, 1.0, 0.75));
    } else if style == Btn::Primary || style == Btn::Gold {
        c.draw_rect(rect(r.position.x, r.position.y, 4.0, r.size.y), ca(0.0, 0.0, 0.0, 0.25));
    }
    let fs = ((r.size.y * 0.34).clamp(13.0, 25.0)) as i32;
    let f = app.f_head.clone();
    let cx = r.position.x + r.size.x * 0.5;
    let cy = r.position.y + r.size.y * 0.5;
    let label = truncate(&f, fs, label, r.size.x - 28.0);
    text_c(c, &f, cx, cy, fs, tcol, &label);
    if style != Btn::Disabled {
        app.zones.push(Zone { rect: r, action });
    }
}

pub fn field_view(
    c: &mut Gd<Control>,
    font: &Gd<Font>,
    r: Rect2,
    value: &str,
    placeholder: &str,
    focused: bool,
    caret_on: bool,
) {
    let bg = if focused { ca(0.035, 0.065, 0.11, 0.96) } else { ca(0.02, 0.032, 0.058, 0.92) };
    c.draw_rect(r, bg);
    if focused {
        c.draw_rect_ex(r.grow(3.0), ca(0.30, 0.88, 1.0, 0.18))
            .filled(false)
            .width(3.0)
            .antialiased(false)
            .done();
    }
    let border = if focused { accent() } else { ca(0.45, 0.55, 0.72, 0.35) };
    c.draw_rect_ex(r, border)
        .filled(false)
        .width(if focused { 2.0 } else { 1.0 })
        .antialiased(false)
        .done();
    let fs = 19;
    let cy = r.position.y + r.size.y * 0.5;
    let pad = 14.0;
    let max_w = r.size.x - pad * 2.0 - 4.0;
    if value.is_empty() {
        if placeholder.is_empty() {
            text_l(c, font, r.position.x + pad, cy + fs as f32 * 0.36, fs, ca(0.55, 0.63, 0.78, 0.55), " ");
        } else {
            text_l(c, font, r.position.x + pad, cy + fs as f32 * 0.36, fs, ca(0.55, 0.63, 0.78, 0.55), placeholder);
        }
        if focused && caret_on {
            c.draw_rect(rect(r.position.x + pad, cy - 12.0, 2.0, 24.0), accent());
        }
        return;
    }
    let w = measure(font, fs, value);
    let shift = if w > max_w { max_w - w } else { 0.0 };
    let x = r.position.x + pad + shift;
    text_l(c, font, x, cy + fs as f32 * 0.36, fs, text_col(), value);
    if focused && caret_on {
        let cx = (x + w + 3.0).min(r.position.x + r.size.x - 8.0);
        c.draw_rect(rect(cx, cy - 12.0, 2.0, 24.0), accent());
    }
}

pub fn labeled_field(
    app: &mut App,
    c: &mut Gd<Control>,
    label: &str,
    _hint: &str,
    r: Rect2,
    focus: Focus,
    placeholder: &str,
) {
    let focused = app.focus == Some(focus);
    let lcol = if focused { accent() } else { muted() };
    text_l(c, &app.f_body.clone(), r.position.x, r.position.y - 12.0, 16, lcol, label);
    let val = app.buf_ref(focus).to_string();
    let ff = if focus == Focus::Name || focus == Focus::Chat {
        app.f_body.clone()
    } else {
        app.f_mono.clone()
    };
    let caret_on = (app.time * 1.9) % 1.0 < 0.58;
    field_view(c, &ff, r, &val, placeholder, focused, caret_on);
    app.zones.push(Zone { rect: r, action: UiAction::Focus(focus) });
}

pub fn toggle_switch(app: &mut App, c: &mut Gd<Control>, r: Rect2, on: bool, action: UiAction) {
    let hover = inside(r, app.mouse_pos);
    let (fill, knob_x) = if on {
        (ca(0.28, 0.68, 1.0, 0.95), r.position.x + r.size.x - r.size.y * 0.5 - 3.0)
    } else {
        (ca(0.08, 0.14, 0.26, 0.95), r.position.x + r.size.y * 0.5 + 3.0)
    };
    let rr = r.size.y * 0.5;
    let cy = r.position.y + rr;
    // pill: circle ends + centre rect
    c.draw_rect(rect(r.position.x + rr, r.position.y, r.size.x - r.size.y, r.size.y), fill);
    c.draw_circle(v2(r.position.x + rr, cy), rr, fill);
    c.draw_circle(v2(r.position.x + r.size.x - rr, cy), rr, fill);
    let knob = if on { dark_text() } else { ca(0.72, 0.80, 0.94, 1.0) };
    c.draw_circle(v2(knob_x, cy), rr - 5.0, knob);
    if hover {
        c.draw_rect_ex(r.grow(4.0), ca(1.0, 1.0, 1.0, 0.35))
            .filled(false)
            .width(1.0)
            .antialiased(false)
            .done();
    }
    app.zones.push(Zone { rect: r.grow(6.0), action });
}

pub fn crosshair_color(app: &App) -> Color {
    let i = app.profile.crosshair.min(CROSS_COLORS.len() - 1);
    let (r, g, b, _) = CROSS_COLORS[i];
    rgb(r, g, b)
}

/// Minimal dot crosshair: just a small round dot (with a dark rim for contrast).
pub fn draw_crosshair(
    c: &mut Gd<Control>,
    center: Vector2,
    color: Color,
    scale: f32,
    pulse: f32,
    alpha: f32,
) {
    let dr = (2.2 * scale + pulse * 0.9).max(1.1);
    let col = Color::from_rgba(color.r, color.g, color.b, alpha);
    let out = Color::from_rgba(0.0, 0.0, 0.0, 0.72 * alpha);
    c.draw_circle(center, dr + 1.5, out);
    c.draw_circle(center, dr, col);
    c.draw_circle(center, (dr * 0.36).max(0.8), Color::from_rgba(1.0, 1.0, 1.0, 0.85 * alpha));
}

pub fn draw_logo(c: &mut Gd<Control>, center: Vector2, r: f32, t: f32, color: Color) {
    let bg = ca(0.02, 0.03, 0.06, 0.9);
    c.draw_circle(center, r, ca(color.r, color.g, color.b, 0.16));
    c.draw_circle(center, r - 3.0, bg);
    // rings
    c.draw_circle(center, r, color);
    c.draw_circle(center, r - 3.0, bg);
    c.draw_circle(center, r * 0.62, ca(color.r, color.g, color.b, 0.22));
    c.draw_circle(center, r * 0.62 - 2.0, bg);
    // tick marks
    let a = t * 0.6;
    for i in 0..4 {
        let ang = a + i as f32 * std::f32::consts::FRAC_PI_2;
        let p = center + v2(ang.cos(), ang.sin()) * (r - 1.5);
        c.draw_circle(p, 3.2, gold());
    }
    // core
    c.draw_circle(center, r * 0.26, color);
    c.draw_circle(center + v2(-r * 0.08, -r * 0.08), r * 0.12, ca(1.0, 1.0, 1.0, 0.75));
}

pub fn sub_header(
    app: &mut App,
    c: &mut Gd<Control>,
    s: Vector2,
    title: &str,
    subtitle: &str,
    back_action: UiAction,
    back_label: &str,
) {
    draw_overlay(c, s, 0.74);
    side_shade(c, s, 520.0);
    let x0 = ((s.x - 1440.0) * 0.5).max(24.0);
    let back = rect(x0, 30.0, 150.0, 44.0);
    button(app, c, back, back_label, back_action, Btn::Ghost);
    let ft = app.f_title.clone();
    text_l(c, &ft, x0 + 174.0, 64.0, 40, text_col(), title);
    if !subtitle.is_empty() {
        let fm = app.f_mono.clone();
        let tw = measure(&ft, 40, title);
        text_l(c, &fm, x0 + 174.0 + tw + 20.0, 62.0, 15, ca(0.60, 0.69, 0.85, 0.9), subtitle);
    }
    c.draw_rect(rect(x0, 96.0, (s.x - x0 * 2.0).min(1440.0), 1.0), ca(0.45, 0.55, 0.75, 0.28));
    c.draw_rect(rect(x0, 96.0, 90.0, 3.0), accent());
    // decorative top-right crosshair mark
    let t = app.time;
    draw_logo(c, v2(s.x - x0 - 28.0, 52.0), 20.0, t, accent());
}

pub fn draw_toast(app: &mut App, c: &mut Gd<Control>, s: Vector2) {
    let Some(t) = app.toast.clone() else { return };
    let (col, icon) = match t.kind {
        1 => (red(), "!"),
        2 => (green(), "OK"),
        _ => (accent(), "i"),
    };
    let a = if t.t < 0.15 {
        t.t / 0.15
    } else if t.t > 3.3 {
        ((3.8 - t.t) / 0.5).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let f = app.f_body.clone();
    let fb = app.f_head.clone();
    let hall=app.screen==Screen::Hall;
    let text = truncate(&f, 18, &t.text, if hall{760.}else{s.x*0.6});
    let tw = measure(&f, 18, &text);
    let w = tw + 78.0;
    let h = 48.0;
    let x = if hall{(s.x+1440.)*0.5-88.-w}else{(s.x-w)*0.5};
    let y = if hall{27.}else{s.y - 84.0 - (1.0 - a) * 14.0};
    let r = rect(x, y, w, h);
    c.draw_rect(r, ca(0.03, 0.045, 0.08, 0.96 * a));
    c.draw_rect_ex(r, ca(col.r, col.g, col.b, 0.7 * a))
        .filled(false)
        .width(1.5)
        .antialiased(false)
        .done();
    c.draw_rect(rect(x, y, 4.0, h), ca(col.r, col.g, col.b, a));
    let cy = y + h * 0.5;
    c.draw_circle(v2(x + 32.0, cy), 11.0, ca(col.r, col.g, col.b, 0.25 * a));
    text_c(c, &fb, x + 32.0, cy, 15, Color::from_rgba(col.r, col.g, col.b, a), icon);
    text_l(c, &f, x + 56.0, cy + 6.5, 18, Color::from_rgba(0.93, 0.96, 1.0, a), &text);
    let _ = &t.text;
}

// ------------------------------------------------------------------ root draw

pub fn draw(app: &mut App, c: &mut Gd<Control>, size: Vector2) {
    app.zones.clear();
    match app.screen {
        Screen::Hall=>hall::menu(app,c,size),
        Screen::Drill=>hall::play(app,c,size),
        Screen::Report=>hall::report(app,c,size),
        Screen::Main => screens::draw_main(app, c, size),
        Screen::Solo => screens::draw_solo(app, c, size),
        Screen::HostSetup => screens::draw_host_setup(app, c, size),
        Screen::JoinSetup => screens::draw_join_setup(app, c, size),
        Screen::Settings => screens::draw_settings(app, c, size),
        Screen::Records => screens::draw_records(app, c, size),
        Screen::Lobby => lobby::draw_lobby(app, c, size),
        Screen::Playing => hud::draw_hud(app, c, size),
        Screen::Results => lobby::draw_results(app, c, size),
    }
    draw_toast(app, c, size);
}

pub fn toast_type(_t: &Toast) -> u8 {
    0
}
