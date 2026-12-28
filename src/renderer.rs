//! Cairo cartoon renderer: guy whipping Antigravity and/or Codex logos.

use std::f64::consts::{PI, TAU};
use std::ffi::{c_char, c_double, c_int, c_void, CString};

const CAIRO_FORMAT_ARGB32: c_int = 0;
const CAIRO_OPERATOR_SOURCE: c_int = 1;
const CAIRO_OPERATOR_OVER: c_int = 2;
const CAIRO_LINE_CAP_ROUND: c_int = 1;
const CAIRO_LINE_JOIN_ROUND: c_int = 1;
const CAIRO_FONT_SLANT_NORMAL: c_int = 0;
const CAIRO_FONT_SLANT_ITALIC: c_int = 1;
const CAIRO_FONT_WEIGHT_BOLD: c_int = 1;

const OUTLINE: (f64, f64, f64, f64) = (0.09, 0.10, 0.14, 1.0);
const WORDS: [&str; 5] = ["¡ZAS!", "CRACK!", "¡DALE!", "¡A CURRAR!", "¡PAF!"];

#[repr(C)]
#[derive(Default)]
struct CairoTextExtents {
    x_bearing: c_double,
    y_bearing: c_double,
    width: c_double,
    height: c_double,
    x_advance: c_double,
    y_advance: c_double,
}

extern "C" {
    fn cairo_image_surface_create(format: c_int, width: c_int, height: c_int) -> *mut c_void;
    fn cairo_surface_destroy(surface: *mut c_void);
    fn cairo_surface_flush(surface: *mut c_void);
    fn cairo_image_surface_get_data(surface: *mut c_void) -> *const u8;
    fn cairo_image_surface_get_stride(surface: *mut c_void) -> c_int;
    fn cairo_surface_write_to_png(surface: *mut c_void, filename: *const c_char) -> c_int;

    fn cairo_create(target: *mut c_void) -> *mut c_void;
    fn cairo_destroy(cr: *mut c_void);
    fn cairo_save(cr: *mut c_void);
    fn cairo_restore(cr: *mut c_void);
    fn cairo_translate(cr: *mut c_void, tx: c_double, ty: c_double);
    fn cairo_rotate(cr: *mut c_void, angle: c_double);
    fn cairo_scale(cr: *mut c_void, sx: c_double, sy: c_double);

    fn cairo_set_operator(cr: *mut c_void, op: c_int);
    fn cairo_set_source_rgba(cr: *mut c_void, r: c_double, g: c_double, b: c_double, a: c_double);
    fn cairo_set_line_width(cr: *mut c_void, width: c_double);
    fn cairo_set_line_cap(cr: *mut c_void, cap: c_int);
    fn cairo_set_line_join(cr: *mut c_void, join: c_int);

    fn cairo_paint(cr: *mut c_void);
    fn cairo_new_sub_path(cr: *mut c_void);
    fn cairo_close_path(cr: *mut c_void);
    fn cairo_move_to(cr: *mut c_void, x: c_double, y: c_double);
    fn cairo_line_to(cr: *mut c_void, x: c_double, y: c_double);
    fn cairo_curve_to(
        cr: *mut c_void,
        x1: c_double,
        y1: c_double,
        x2: c_double,
        y2: c_double,
        x3: c_double,
        y3: c_double,
    );
    fn cairo_arc(
        cr: *mut c_void,
        xc: c_double,
        yc: c_double,
        radius: c_double,
        angle1: c_double,
        angle2: c_double,
    );

    fn cairo_fill(cr: *mut c_void);
    fn cairo_fill_preserve(cr: *mut c_void);
    fn cairo_stroke(cr: *mut c_void);
    fn cairo_stroke_preserve(cr: *mut c_void);

    fn cairo_select_font_face(
        cr: *mut c_void,
        family: *const c_char,
        slant: c_int,
        weight: c_int,
    );
    fn cairo_set_font_size(cr: *mut c_void, size: c_double);
    fn cairo_text_extents(cr: *mut c_void, utf8: *const c_char, extents: *mut CairoTextExtents);
    fn cairo_show_text(cr: *mut c_void, utf8: *const c_char);
    fn cairo_text_path(cr: *mut c_void, utf8: *const c_char);
}

#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[inline]
fn ease_out_back(t: f64) -> f64 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

unsafe fn rounded_rect(cr: *mut c_void, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + w - r, y + r, r, -PI / 2.0, 0.0);
    cairo_arc(cr, x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cairo_arc(cr, x + r, y + h - r, r, PI / 2.0, PI);
    cairo_arc(cr, x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cairo_close_path(cr);
}

unsafe fn stroke_and_fill(
    cr: *mut c_void,
    fill: (f64, f64, f64, f64),
    stroke: (f64, f64, f64, f64),
    line_width: f64,
) {
    cairo_set_source_rgba(cr, fill.0, fill.1, fill.2, fill.3);
    cairo_fill_preserve(cr);
    cairo_set_source_rgba(cr, stroke.0, stroke.1, stroke.2, stroke.3);
    cairo_set_line_width(cr, line_width);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_stroke(cr);
}

unsafe fn draw_sweat_drop(cr: *mut c_void, x: f64, y: f64, size: f64, angle: f64) {
    cairo_save(cr);
    cairo_translate(cr, x, y);
    cairo_rotate(cr, angle);
    cairo_move_to(cr, 0.0, -size);
    cairo_curve_to(
        cr,
        size * 0.75,
        -size * 0.1,
        size * 0.75,
        size * 0.85,
        0.0,
        size * 0.95,
    );
    cairo_curve_to(
        cr,
        -size * 0.75,
        size * 0.85,
        -size * 0.75,
        -size * 0.1,
        0.0,
        -size,
    );
    cairo_close_path(cr);
    stroke_and_fill(cr, (0.35, 0.80, 1.0, 1.0), OUTLINE, 2.0);

    cairo_arc(cr, -size * 0.2, size * 0.15, size * 0.18, 0.0, TAU);
    cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, 1.0);
    cairo_fill(cr);
    cairo_restore(cr);
}

unsafe fn draw_starburst(
    cr: *mut c_void,
    cx: f64,
    cy: f64,
    outer_r: f64,
    inner_r: f64,
    points: usize,
    rot: f64,
    fill: (f64, f64, f64, f64),
    stroke_width: f64,
) {
    cairo_save(cr);
    cairo_translate(cr, cx, cy);
    cairo_rotate(cr, rot);
    for i in 0..(points * 2) {
        let ang = (i as f64) * PI / (points as f64);
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        let (px, py) = (ang.cos() * r, ang.sin() * r);
        if i == 0 {
            cairo_move_to(cr, px, py);
        } else {
            cairo_line_to(cr, px, py);
        }
    }
    cairo_close_path(cr);
    stroke_and_fill(cr, fill, OUTLINE, stroke_width);
    cairo_restore(cr);
}

unsafe fn draw_antigravity_symbol(cr: *mut c_void, r: f64) {
    cairo_save(cr);
    let s = r / 30.0;
    cairo_scale(cr, s, s);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);

    cairo_move_to(cr, -18.0, 17.0);
    cairo_curve_to(cr, -11.0, -18.0, 11.0, -18.0, 18.0, 17.0);
    cairo_curve_to(cr, 11.0, 8.0, -11.0, 8.0, -18.0, 17.0);
    cairo_close_path(cr);
    cairo_set_source_rgba(cr, 0.10, 0.13, 0.20, 1.0);
    cairo_fill(cr);

    // Blue left-lower
    cairo_move_to(cr, -17.0, 16.0);
    cairo_curve_to(cr, -14.0, 2.0, -9.0, -10.0, -2.0, -16.0);
    cairo_set_source_rgba(cr, 0.26, 0.52, 0.96, 1.0);
    cairo_set_line_width(cr, 7.5);
    cairo_stroke(cr);

    // Red apex
    cairo_move_to(cr, -4.0, -15.0);
    cairo_curve_to(cr, 0.0, -19.0, 3.0, -17.0, 7.0, -9.0);
    cairo_set_source_rgba(cr, 0.92, 0.26, 0.21, 1.0);
    cairo_set_line_width(cr, 7.5);
    cairo_stroke(cr);

    // Yellow right leg
    cairo_move_to(cr, 6.0, -10.0);
    cairo_curve_to(cr, 11.0, 0.0, 14.0, 8.0, 17.0, 16.0);
    cairo_set_source_rgba(cr, 0.98, 0.74, 0.02, 1.0);
    cairo_set_line_width(cr, 7.5);
    cairo_stroke(cr);

    // Green inner bridge
    cairo_move_to(cr, -12.0, 11.0);
    cairo_curve_to(cr, -4.0, 3.0, 5.0, 3.0, 12.0, 11.0);
    cairo_set_source_rgba(cr, 0.20, 0.66, 0.33, 1.0);
    cairo_set_line_width(cr, 6.2);
    cairo_stroke(cr);

    // Highlight at apex
    cairo_arc(cr, 0.0, -14.0, 2.3, 0.0, TAU);
    cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, 0.9);
    cairo_fill(cr);
    cairo_restore(cr);
}

unsafe fn draw_codex_symbol(cr: *mut c_void, r: f64) {
    cairo_save(cr);
    let s = r / 30.0;
    cairo_scale(cr, s, s);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);

    for i in 0..6 {
        let ang = (i as f64) * (PI / 3.0) - PI / 6.0;
        cairo_save(cr);
        cairo_rotate(cr, ang);

        cairo_move_to(cr, -6.0, -5.0);
        cairo_line_to(cr, -6.0, -14.5);
        cairo_arc(cr, 2.0, -14.5, 8.0, PI, 0.0);
        cairo_line_to(cr, 10.0, -6.0);
        cairo_set_source_rgba(cr, 0.06, 0.64, 0.50, 1.0);
        cairo_set_line_width(cr, 5.6);
        cairo_stroke(cr);

        cairo_move_to(cr, -6.0, -5.0);
        cairo_line_to(cr, -6.0, -14.5);
        cairo_arc(cr, 2.0, -14.5, 8.0, PI, 0.0);
        cairo_line_to(cr, 10.0, -6.0);
        cairo_set_source_rgba(cr, 0.88, 1.0, 0.96, 1.0);
        cairo_set_line_width(cr, 2.5);
        cairo_stroke(cr);
        cairo_restore(cr);
    }

    for i in 0..6 {
        let ang = (i as f64) * (PI / 3.0);
        let (px, py) = (ang.cos() * 5.2, ang.sin() * 5.2);
        if i == 0 {
            cairo_move_to(cr, px, py);
        } else {
            cairo_line_to(cr, px, py);
        }
    }
    cairo_close_path(cr);
    cairo_set_source_rgba(cr, 0.07, 0.13, 0.12, 1.0);
    cairo_fill(cr);
    cairo_restore(cr);
}

unsafe fn draw_logo_target(
    cr: *mut c_void,
    kind: &str,
    cx: f64,
    cy: f64,
    hit_strength: f64,
    t: f64,
    radius: f64,
) {
    let recoil_x = hit_strength * 12.0 + (t * 42.0).sin() * hit_strength * 3.5;
    let recoil_y = -hit_strength * 4.0 + (t * 35.0).cos() * hit_strength * 2.0;
    let tilt = hit_strength * 0.24;
    let sx = 1.0 - hit_strength * 0.16;
    let sy = 1.0 + hit_strength * 0.16;

    let tremble_x = (t * 28.0 + if kind == "codex" { 1.7 } else { 0.0 }).sin() * 0.9;
    let tremble_y = (t * 23.0).cos() * 0.7;

    cairo_save(cr);
    cairo_translate(cr, cx + recoil_x + tremble_x, cy + recoil_y + tremble_y);
    cairo_rotate(cr, tilt);
    cairo_scale(cr, sx, sy);

    let is_agy = kind == "antigravity";
    let mut bg = if is_agy {
        (0.10, 0.13, 0.21, 1.0)
    } else {
        (0.07, 0.15, 0.14, 1.0)
    };
    let mut rim = if is_agy {
        (0.32, 0.56, 0.96, 1.0)
    } else {
        (0.08, 0.70, 0.55, 1.0)
    };
    if hit_strength > 0.35 {
        bg = (
            lerp(bg.0, 0.55, hit_strength * 0.5),
            lerp(bg.1, 0.14, hit_strength * 0.5),
            lerp(bg.2, 0.16, hit_strength * 0.5),
            1.0,
        );
        rim = (1.0, 0.82, 0.22, 1.0);
    }

    let size = radius * 2.0;
    rounded_rect(cr, -radius, -radius, size, size, 16.0);
    stroke_and_fill(cr, bg, OUTLINE, 3.6);

    rounded_rect(
        cr,
        -radius + 3.2,
        -radius + 3.2,
        size - 6.4,
        size - 6.4,
        13.0,
    );
    cairo_set_source_rgba(cr, rim.0, rim.1, rim.2, rim.3);
    cairo_set_line_width(cr, 2.2);
    cairo_stroke(cr);

    if is_agy {
        draw_antigravity_symbol(cr, radius * 0.74);
    } else {
        draw_codex_symbol(cr, radius * 0.74);
    }

    // Reactive cartoon eyes
    cairo_save(cr);
    cairo_translate(cr, 0.0, radius - 10.0);
    if hit_strength > 0.25 {
        cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, 1.0);
        cairo_set_line_width(cr, 2.4);
        cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
        cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
        cairo_move_to(cr, -10.0, -3.0);
        cairo_line_to(cr, -5.0, 0.0);
        cairo_line_to(cr, -10.0, 3.0);
        cairo_move_to(cr, 10.0, -3.0);
        cairo_line_to(cr, 5.0, 0.0);
        cairo_line_to(cr, 10.0, 3.0);
        cairo_stroke(cr);
    } else {
        for dx in [-7.5, 7.5] {
            cairo_arc(cr, dx, 0.0, 3.6, 0.0, TAU);
            stroke_and_fill(cr, (1.0, 1.0, 1.0, 1.0), OUTLINE, 1.6);
            cairo_arc(cr, dx - 0.9, 0.2, 1.5, 0.0, TAU);
            cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
            cairo_fill(cr);
        }
    }
    cairo_restore(cr);
    cairo_restore(cr);

    // Flying sweat drops
    let drop_phase = (t * 2.1 + if kind == "codex" { 0.5 } else { 0.0 }) % 1.0;
    if hit_strength > 0.15 || drop_phase < 0.65 {
        let p = drop_phase;
        let dx = cx + radius * 0.85 + p * 18.0 + hit_strength * 8.0;
        let dy = cy - radius * 0.75 - (p * PI).sin() * 14.0 + p * 10.0;
        draw_sweat_drop(cr, dx, dy, 5.2 * (1.0 - p * 0.35), 0.55);
    }
    if hit_strength > 0.35 {
        draw_sweat_drop(
            cr,
            cx + radius * 0.45 + hit_strength * 18.0,
            cy - radius * 1.05 - hit_strength * 10.0,
            5.8,
            0.25,
        );
    }

    // Pill label underneath
    let label = if is_agy { "ANTIGRAVITY" } else { "CODEX" };
    let c_font = CString::new("DejaVu Sans").unwrap();
    let c_label = CString::new(label).unwrap();
    cairo_save(cr);
    cairo_select_font_face(
        cr,
        c_font.as_ptr(),
        CAIRO_FONT_SLANT_NORMAL,
        CAIRO_FONT_WEIGHT_BOLD,
    );
    cairo_set_font_size(cr, 9.5);
    let mut ext = CairoTextExtents::default();
    cairo_text_extents(cr, c_label.as_ptr(), &mut ext);
    let pw = ext.width + 14.0;
    let ph = 16.0;
    let px = cx - pw / 2.0 + recoil_x * 0.35;
    let py = cy + radius + 5.0;
    rounded_rect(cr, px, py, pw, ph, 7.0);
    let pill_bg = if is_agy {
        (0.14, 0.24, 0.44, 1.0)
    } else {
        (0.07, 0.33, 0.26, 1.0)
    };
    stroke_and_fill(cr, pill_bg, OUTLINE, 2.2);
    cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, 1.0);
    cairo_move_to(cr, px + 7.0, py + 11.8);
    cairo_show_text(cr, c_label.as_ptr());
    cairo_restore(cr);
}

unsafe fn draw_whip_guy(
    cr: *mut c_void,
    base_x: f64,
    base_y: f64,
    phase: f64,
    target_x: f64,
    target_y: f64,
    crack_index: usize,
) {
    let (lean, arm_angle, mouth_open) = if phase < 0.42 {
        let u = phase / 0.42;
        let ease = 0.5 - 0.5 * (u * PI).cos();
        (lerp(0.05, -0.26, ease), lerp(-0.4, -2.55, ease), 0.2)
    } else if phase < 0.58 {
        let u = (phase - 0.42) / 0.16;
        let ease = ease_out_back(u).clamp(0.0, 1.15);
        (
            lerp(-0.26, 0.28, (u * 1.2).min(1.0)),
            lerp(-2.55, 0.22, ease.min(1.1)),
            lerp(0.3, 1.0, u),
        )
    } else if phase < 0.74 {
        let u = (phase - 0.58) / 0.16;
        (lerp(0.28, 0.18, u), lerp(0.22, 0.35, u), lerp(1.0, 0.55, u))
    } else {
        let u = (phase - 0.74) / 0.26;
        let ease = 0.5 - 0.5 * (u * PI).cos();
        (
            lerp(0.18, 0.05, ease),
            lerp(0.35, -0.4, ease),
            lerp(0.55, 0.2, ease),
        )
    };

    // Ground shadow
    cairo_save(cr);
    cairo_translate(cr, base_x + 4.0, base_y + 28.0);
    cairo_scale(cr, 1.0, 0.30);
    cairo_arc(cr, 0.0, 0.0, 34.0, 0.0, TAU);
    cairo_set_source_rgba(cr, 0.08, 0.09, 0.13, 1.0);
    cairo_fill(cr);
    cairo_restore(cr);

    let hip_x = base_x + lean * 12.0;
    let hip_y = base_y - 2.0;

    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);

    // Back leg
    cairo_move_to(cr, hip_x - 6.0, hip_y);
    cairo_line_to(cr, base_x - 20.0, base_y + 13.0);
    cairo_line_to(cr, base_x - 24.0, base_y + 26.0);
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 13.5);
    cairo_stroke(cr);
    cairo_move_to(cr, hip_x - 6.0, hip_y);
    cairo_line_to(cr, base_x - 20.0, base_y + 13.0);
    cairo_line_to(cr, base_x - 24.0, base_y + 26.0);
    cairo_set_source_rgba(cr, 0.18, 0.26, 0.38, 1.0);
    cairo_set_line_width(cr, 8.0);
    cairo_stroke(cr);

    // Front leg
    cairo_move_to(cr, hip_x + 6.0, hip_y);
    cairo_line_to(cr, base_x + 22.0, base_y + 11.0);
    cairo_line_to(cr, base_x + 20.0, base_y + 26.0);
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 13.5);
    cairo_stroke(cr);
    cairo_move_to(cr, hip_x + 6.0, hip_y);
    cairo_line_to(cr, base_x + 22.0, base_y + 11.0);
    cairo_line_to(cr, base_x + 20.0, base_y + 26.0);
    cairo_set_source_rgba(cr, 0.22, 0.32, 0.46, 1.0);
    cairo_set_line_width(cr, 8.0);
    cairo_stroke(cr);

    // Sneakers
    for (sx, sy) in [(base_x - 22.0, base_y + 26.0), (base_x + 24.0, base_y + 26.0)] {
        rounded_rect(cr, sx - 9.0, sy - 5.0, 20.0, 9.0, 4.0);
        stroke_and_fill(cr, (0.90, 0.25, 0.22, 1.0), OUTLINE, 2.5);
        cairo_move_to(cr, sx - 7.0, sy + 2.0);
        cairo_line_to(cr, sx + 9.0, sy + 2.0);
        cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, 1.0);
        cairo_set_line_width(cr, 2.0);
        cairo_stroke(cr);
    }

    // Torso & head
    cairo_save(cr);
    cairo_translate(cr, hip_x, hip_y);
    cairo_rotate(cr, lean);

    // Back arm
    cairo_move_to(cr, -10.0, -28.0);
    cairo_line_to(cr, -26.0, -16.0);
    cairo_line_to(cr, -22.0, -4.0);
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 11.5);
    cairo_stroke(cr);
    cairo_move_to(cr, -10.0, -28.0);
    cairo_line_to(cr, -26.0, -16.0);
    cairo_line_to(cr, -22.0, -4.0);
    cairo_set_source_rgba(cr, 0.95, 0.34, 0.22, 1.0);
    cairo_set_line_width(cr, 6.5);
    cairo_stroke(cr);
    cairo_arc(cr, -22.0, -3.0, 4.8, 0.0, TAU);
    stroke_and_fill(cr, (0.97, 0.77, 0.62, 1.0), OUTLINE, 2.2);

    // Hoodie torso
    rounded_rect(cr, -15.0, -38.0, 30.0, 40.0, 10.0);
    stroke_and_fill(cr, (0.96, 0.36, 0.23, 1.0), OUTLINE, 3.2);

    cairo_move_to(cr, -8.0, -36.0);
    cairo_curve_to(cr, 0.0, -30.0, 8.0, -36.0, 8.0, -36.0);
    cairo_set_source_rgba(cr, 0.75, 0.22, 0.14, 1.0);
    cairo_set_line_width(cr, 3.0);
    cairo_stroke(cr);
    for dx in [-3.5, 3.5] {
        cairo_move_to(cr, dx, -33.0);
        cairo_line_to(cr, dx + lean * 8.0, -21.0);
        cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, 1.0);
        cairo_set_line_width(cr, 2.0);
        cairo_stroke(cr);
    }

    // Head
    cairo_save(cr);
    cairo_translate(cr, 2.0, -55.0);

    // Fluttering red headband tails
    let tail_wave = (phase * TAU * 2.0).sin() * 5.0;
    cairo_move_to(cr, -14.0, -4.0);
    cairo_curve_to(
        cr,
        -26.0,
        -9.0 + tail_wave,
        -32.0,
        -2.0 - tail_wave,
        -38.0,
        -6.0 + tail_wave,
    );
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 7.0);
    cairo_stroke(cr);
    cairo_move_to(cr, -14.0, -4.0);
    cairo_curve_to(
        cr,
        -26.0,
        -9.0 + tail_wave,
        -32.0,
        -2.0 - tail_wave,
        -38.0,
        -6.0 + tail_wave,
    );
    cairo_set_source_rgba(cr, 0.92, 0.18, 0.22, 1.0);
    cairo_set_line_width(cr, 3.4);
    cairo_stroke(cr);

    // Face
    cairo_arc(cr, 0.0, 0.0, 17.5, 0.0, TAU);
    stroke_and_fill(cr, (0.97, 0.77, 0.62, 1.0), OUTLINE, 3.0);

    // Spiky hair
    cairo_move_to(cr, -17.0, -4.0);
    cairo_line_to(cr, -20.0, -14.0);
    cairo_line_to(cr, -10.0, -13.0);
    cairo_line_to(cr, -12.0, -23.0);
    cairo_line_to(cr, -2.0, -17.0);
    cairo_line_to(cr, 3.0, -25.0);
    cairo_line_to(cr, 9.0, -17.0);
    cairo_line_to(cr, 18.0, -20.0);
    cairo_line_to(cr, 16.0, -7.0);
    cairo_curve_to(cr, 6.0, -11.0, -6.0, -11.0, -17.0, -4.0);
    cairo_close_path(cr);
    stroke_and_fill(cr, (0.14, 0.15, 0.20, 1.0), OUTLINE, 2.5);

    // Red headband
    rounded_rect(cr, -17.0, -10.5, 34.0, 6.2, 2.5);
    stroke_and_fill(cr, (0.92, 0.18, 0.22, 1.0), OUTLINE, 2.2);

    // Eyes
    for ex in [2.5, 11.5] {
        cairo_arc(cr, ex, 0.5, 3.1, 0.0, TAU);
        stroke_and_fill(cr, (1.0, 1.0, 1.0, 1.0), OUTLINE, 1.6);
        cairo_arc(cr, ex + 1.0, 0.5, 1.4, 0.0, TAU);
        cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
        cairo_fill(cr);
    }

    // Eyebrows
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 2.6);
    cairo_move_to(cr, -1.5, -4.5);
    cairo_line_to(cr, 6.0, -2.0);
    cairo_move_to(cr, 8.5, -2.0);
    cairo_line_to(cr, 15.5, -4.5);
    cairo_stroke(cr);

    // Mouth
    if mouth_open > 0.5 {
        rounded_rect(cr, 2.0, 5.5, 10.5, 7.2, 3.0);
        stroke_and_fill(cr, (0.55, 0.10, 0.14, 1.0), OUTLINE, 2.0);
        cairo_move_to(cr, 3.8, 7.2);
        cairo_line_to(cr, 10.8, 7.2);
        cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, 1.0);
        cairo_set_line_width(cr, 2.0);
        cairo_stroke(cr);
    } else {
        cairo_move_to(cr, 2.0, 8.5);
        cairo_curve_to(cr, 6.0, 11.0, 10.0, 10.5, 12.5, 7.5);
        cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
        cairo_set_line_width(cr, 2.4);
        cairo_stroke(cr);
    }

    cairo_restore(cr); // end head

    // Whip arm
    let (sh_x, sh_y) = (8.0, -28.0);
    let arm_len = 28.0;
    let local_hx = sh_x + arm_angle.cos() * arm_len;
    let local_hy = sh_y + arm_angle.sin() * arm_len;

    cairo_move_to(cr, sh_x, sh_y);
    cairo_line_to(cr, local_hx, local_hy);
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 12.0);
    cairo_stroke(cr);
    cairo_move_to(cr, sh_x, sh_y);
    cairo_line_to(cr, local_hx, local_hy);
    cairo_set_source_rgba(cr, 0.96, 0.36, 0.23, 1.0);
    cairo_set_line_width(cr, 6.8);
    cairo_stroke(cr);

    cairo_arc(cr, local_hx, local_hy, 5.2, 0.0, TAU);
    stroke_and_fill(cr, (0.97, 0.77, 0.62, 1.0), OUTLINE, 2.2);

    let (c, s) = (lean.cos(), lean.sin());
    let hand_x = hip_x + local_hx * c - local_hy * s;
    let hand_y = hip_y + local_hx * s + local_hy * c;

    cairo_restore(cr); // end torso

    // Whip handle
    let handle_ang = arm_angle + lean + 0.35;
    let h_end_x = hand_x + handle_ang.cos() * 14.0;
    let h_end_y = hand_y + handle_ang.sin() * 14.0;
    cairo_move_to(cr, hand_x, hand_y);
    cairo_line_to(cr, h_end_x, h_end_y);
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 7.0);
    cairo_stroke(cr);
    cairo_move_to(cr, hand_x, hand_y);
    cairo_line_to(cr, h_end_x, h_end_y);
    cairo_set_source_rgba(cr, 0.45, 0.24, 0.12, 1.0);
    cairo_set_line_width(cr, 3.6);
    cairo_stroke(cr);

    // Whip lash Bezier curve
    let (c1x, c1y, c2x, c2y, tip_x, tip_y) = if phase < 0.42 {
        let u = phase / 0.42;
        (
            hand_x - 35.0 * u - 10.0,
            hand_y - 52.0 * u - 18.0,
            base_x - 58.0 * u - 12.0,
            base_y - 70.0 + 35.0 * (u * PI).sin(),
            base_x - 45.0 * u - 16.0,
            base_y - 22.0 - 20.0 * (u * PI).cos(),
        )
    } else if phase < 0.58 {
        let u = (phase - 0.42) / 0.16;
        if u > 0.25 {
            cairo_save(cr);
            cairo_move_to(cr, hand_x - 10.0, hand_y - 45.0);
            cairo_curve_to(
                cr,
                lerp(hand_x, target_x, 0.45),
                hand_y.min(target_y) - 62.0,
                lerp(hand_x, target_x, 0.8),
                target_y - 34.0,
                target_x - 18.0,
                target_y - 8.0,
            );
            cairo_set_source_rgba(cr, 1.0, 0.94, 0.65, 0.85);
            cairo_set_line_width(cr, 3.2);
            cairo_stroke(cr);
            cairo_restore(cr);
        }
        let tip_x = lerp(base_x - 50.0, target_x - 28.0, u);
        let tip_y = lerp(base_y - 42.0, target_y - 4.0, u);
        let arc_lift = (u * PI).sin() * 58.0;
        (
            lerp(hand_x, tip_x, 0.35),
            lerp(hand_y, tip_y, 0.35) - arc_lift,
            lerp(hand_x, tip_x, 0.72),
            lerp(hand_y, tip_y, 0.72) + arc_lift * 0.45,
            tip_x,
            tip_y,
        )
    } else if phase < 0.74 {
        let u = (phase - 0.58) / 0.16;
        let tip_x = target_x - 28.0 - u * 6.0;
        let tip_y = target_y - 4.0 + (u * PI * 2.0).sin() * 5.0;
        let wave = (u * PI * 2.0).sin() * 16.0;
        (
            lerp(h_end_x, tip_x, 0.34),
            lerp(h_end_y, tip_y, 0.34) - 42.0 + wave,
            lerp(h_end_x, tip_x, 0.72),
            lerp(h_end_y, tip_y, 0.72) + 34.0 - wave,
            tip_x,
            tip_y,
        )
    } else {
        let u = (phase - 0.74) / 0.26;
        let tip_x = lerp(target_x - 34.0, base_x + 42.0, u);
        let tip_y = lerp(target_y + 4.0, base_y + 20.0, u);
        (
            lerp(h_end_x, tip_x, 0.35),
            lerp(h_end_y, tip_y, 0.35) + 22.0,
            lerp(h_end_x, tip_x, 0.72),
            lerp(h_end_y, tip_y, 0.72) + 26.0,
            tip_x,
            tip_y,
        )
    };

    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_move_to(cr, h_end_x, h_end_y);
    cairo_curve_to(cr, c1x, c1y, c2x, c2y, tip_x, tip_y);
    cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
    cairo_set_line_width(cr, 6.6);
    cairo_stroke(cr);

    cairo_move_to(cr, h_end_x, h_end_y);
    cairo_curve_to(cr, c1x, c1y, c2x, c2y, tip_x, tip_y);
    cairo_set_source_rgba(cr, 0.62, 0.35, 0.16, 1.0);
    cairo_set_line_width(cr, 3.4);
    cairo_stroke(cr);

    // Red cracker tip
    cairo_arc(cr, tip_x, tip_y, 3.8, 0.0, TAU);
    stroke_and_fill(cr, (0.95, 0.22, 0.20, 1.0), OUTLINE, 1.8);

    // Impact starburst + comic word
    if (0.55..=0.74).contains(&phase) {
        let u = (phase - 0.55) / 0.19;
        let pop = ((u * 1.4).min(1.0) * PI).sin();
        let star_r = 11.0 + pop * 11.0;
        draw_starburst(
            cr,
            tip_x + 2.0,
            tip_y,
            star_r,
            star_r * 0.46,
            8,
            u * 0.6,
            (1.0, 0.86, 0.18, 1.0),
            2.2,
        );
        draw_starburst(
            cr,
            tip_x + 2.0,
            tip_y,
            star_r * 0.55,
            star_r * 0.24,
            6,
            -u * 0.8,
            (1.0, 1.0, 1.0, 1.0),
            1.4,
        );

        let word = WORDS[crack_index % WORDS.len()];
        let c_font = CString::new("DejaVu Sans").unwrap();
        let c_word = CString::new(word).unwrap();
        cairo_save(cr);
        cairo_translate(cr, tip_x - 10.0, tip_y - 34.0 - u * 12.0);
        cairo_rotate(cr, -0.14 + ((crack_index % 2) as f64) * 0.24);
        cairo_select_font_face(
            cr,
            c_font.as_ptr(),
            CAIRO_FONT_SLANT_ITALIC,
            CAIRO_FONT_WEIGHT_BOLD,
        );
        cairo_set_font_size(cr, 14.5);
        let mut ext = CairoTextExtents::default();
        cairo_text_extents(cr, c_word.as_ptr(), &mut ext);
        cairo_move_to(cr, -ext.width / 2.0, 0.0);
        cairo_text_path(cr, c_word.as_ptr());
        cairo_set_source_rgba(cr, OUTLINE.0, OUTLINE.1, OUTLINE.2, OUTLINE.3);
        cairo_set_line_width(cr, 4.8);
        cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
        cairo_stroke_preserve(cr);
        cairo_set_source_rgba(cr, 1.0, 0.92, 0.22, 1.0);
        cairo_fill(cr);
        cairo_restore(cr);
    }
}

pub struct WhipSceneRenderer {
    scale: f64,
}

impl WhipSceneRenderer {
    pub fn new(scale: f64) -> Self {
        Self {
            scale: scale.clamp(0.5, 2.5),
        }
    }

    pub fn canvas_size(&self, targets: &[&str]) -> (u32, u32) {
        let both = targets.len() >= 2;
        let (base_w, base_h) = if both { (415.0, 220.0) } else { (335.0, 200.0) };
        (
            (base_w * self.scale).round() as u32,
            (base_h * self.scale).round() as u32,
        )
    }

    unsafe fn render_to_surface(&self, t: f64, targets: &[&str]) -> (*mut c_void, u32, u32) {
        let mut ordered = Vec::new();
        if targets.contains(&"antigravity") {
            ordered.push("antigravity");
        }
        if targets.contains(&"codex") {
            ordered.push("codex");
        }
        if ordered.is_empty() {
            ordered.push("antigravity");
        }

        let both = ordered.len() >= 2;
        let (w, h) = self.canvas_size(&ordered);
        let surface = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, w as c_int, h as c_int);
        let cr = cairo_create(surface);
        cairo_scale(cr, self.scale, self.scale);

        cairo_set_operator(cr, CAIRO_OPERATOR_SOURCE);
        cairo_set_source_rgba(cr, 0.0, 0.0, 0.0, 0.0);
        cairo_paint(cr);
        cairo_set_operator(cr, CAIRO_OPERATOR_OVER);

        let cycle_duration = if both { 0.68 } else { 0.86 };
        let cycle_pos = t / cycle_duration;
        let crack_index = cycle_pos.floor() as usize;
        let phase = cycle_pos - (crack_index as f64);

        let (active_kind, guy_x, guy_y, logo_radius) = if both {
            (ordered[crack_index % 2], 88.0, 158.0, 30.0)
        } else {
            (ordered[0], 88.0, 142.0, 35.0)
        };

        let pos_for = |kind: &str| -> (f64, f64) {
            if both {
                if kind == "antigravity" {
                    (256.0, 74.0)
                } else {
                    (346.0, 146.0)
                }
            } else {
                (252.0, 118.0)
            }
        };

        let hit_for = |kind: &str| -> f64 {
            if kind != active_kind {
                if both && phase < 0.22 {
                    return (1.0 - phase / 0.22) * 0.45;
                }
                return 0.0;
            }
            if (0.56..=0.86).contains(&phase) {
                let u = (phase - 0.56) / 0.30;
                return ((u * 2.2).min(1.0) * PI * 0.5).sin() * (1.0 - u);
            }
            0.0
        };

        for &kind in &ordered {
            let (tx, ty) = pos_for(kind);
            draw_logo_target(cr, kind, tx, ty, hit_for(kind), t, logo_radius);
        }

        let (aim_x, aim_y) = pos_for(active_kind);
        draw_whip_guy(cr, guy_x, guy_y, phase, aim_x, aim_y, crack_index);

        cairo_surface_flush(surface);
        cairo_destroy(cr);
        (surface, w, h)
    }

    pub fn render_bgra(&self, t: f64, targets: &[&str]) -> (Vec<u8>, u32, u32) {
        unsafe {
            let (surface, w, h) = self.render_to_surface(t, targets);
            let stride = cairo_image_surface_get_stride(surface) as usize;
            let data = cairo_image_surface_get_data(surface);
            let bytes = std::slice::from_raw_parts(data, stride * (h as usize)).to_vec();
            cairo_surface_destroy(surface);
            (bytes, w, h)
        }
    }

    pub fn render_png(&self, t: f64, targets: &[&str], out_path: &str) -> Result<(), String> {
        let c_path = CString::new(out_path).map_err(|e| e.to_string())?;
        unsafe {
            let (surface, _, _) = self.render_to_surface(t, targets);
            let status = cairo_surface_write_to_png(surface, c_path.as_ptr());
            cairo_surface_destroy(surface);
            if status == 0 {
                Ok(())
            } else {
                Err(format!("cairo_surface_write_to_png failed with status {status}"))
            }
        }
    }
}
