use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{
    App, Bounds, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, ShapedLine,
    StrokeOptions, Styled, TextAlign, TextRun, Window, canvas, fill, font, point, px, quad, rgb,
    size,
};

#[derive(Hash, PartialEq, Eq)]
struct ShapedLineKey {
    text: String,
    family: u8,
    font_size_q: i32,
    h: u32,
    s: u32,
    l: u32,
    a: u32,
}

const MAX_SHAPED_LINE_CACHE: usize = 2048;

thread_local! {
    static SHAPED_LINE_CACHE: RefCell<HashMap<ShapedLineKey, ShapedLine>> =
        RefCell::new(HashMap::new());
}

use crate::geometry::{Rect, Vec2, Viewport};
use crate::hit_test::{SnapGuide, handle_positions};
use crate::io::arrowhead_points;
use crate::scene::{
    Element, ElementKind, FillStyle, FontFamily, StrokeStyle, Style, TEXT_FONT_SIZE,
    TEXT_LINE_HEIGHT, parse_hex_rgb,
};

pub fn selection_pad_world(vp: Viewport) -> f32 {
    8.0 / vp.zoom.max(0.25)
}

#[derive(Debug, Clone, Copy)]
pub struct CanvasTheme {
    pub dark: bool,
    pub bg_hex: &'static str,
    pub bg: Hsla,
    pub grid_dot: Hsla,
    pub origin_axis: Hsla,
    pub panel_bg: Hsla,
    pub panel_border: Hsla,
    pub surface_subtle: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub selection: Hsla,
    pub marquee_fill: Hsla,
    pub hover_outline: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
}

impl CanvasTheme {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg_hex: "#121212",
            bg: rgb(0x121212).into(),
            grid_dot: rgb(0x484856).alpha(0.75).into(),
            origin_axis: rgb(0xa8a5ff).alpha(0.24).into(),
            panel_bg: rgb(0x232329).alpha(0.96).into(),
            panel_border: rgb(0x363642).into(),
            surface_subtle: rgb(0x2c2c35).into(),
            surface_hover: rgb(0x32323d).into(),
            surface_active: rgb(0x403e6a).into(),
            text: rgb(0xececf2).into(),
            text_muted: rgb(0x9a9ab0).into(),
            accent: rgb(0xb8b5ff).into(),
            selection: rgb(0x8b87f5).into(),
            marquee_fill: rgb(0x8b87f5).alpha(0.14).into(),
            hover_outline: rgb(0x8b87f5).alpha(0.45).into(),
            danger: rgb(0xf87171).into(),
            danger_bg: rgb(0xef4444).alpha(0.18).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg_hex: "#ffffff",
            bg: rgb(0xffffff).into(),
            grid_dot: rgb(0xcbd0da).alpha(0.92).into(),
            origin_axis: rgb(0x6965db).alpha(0.2).into(),
            panel_bg: rgb(0xffffff).alpha(0.98).into(),
            panel_border: rgb(0xe6e7ec).into(),
            surface_subtle: rgb(0xf5f5f7).into(),
            surface_hover: rgb(0xf1f0ff).into(),
            surface_active: rgb(0xe0dfff).into(),
            text: rgb(0x1b1b1f).into(),
            text_muted: rgb(0x767686).into(),
            accent: rgb(0x5b57d1).into(),
            selection: rgb(0x6965db).into(),
            marquee_fill: rgb(0x6965db).alpha(0.08).into(),
            hover_outline: rgb(0x6965db).alpha(0.35).into(),
            danger: rgb(0xc92a2a).into(),
            danger_bg: rgb(0xffe3e3).into(),
        }
    }
}

pub(crate) fn resolve_stroke_rgb(rgb_val: u32, dark: bool) -> u32 {
    if dark && (rgb_val == 0x1e1e1e || rgb_val == 0x1e293b) {
        0xf1f1f4
    } else if !dark && (rgb_val == 0xe6e9f0 || rgb_val == 0xf1f1f4) {
        0x1e1e1e
    } else {
        rgb_val
    }
}

pub fn swatch_hsla(rgb_val: u32, theme: &CanvasTheme) -> Hsla {
    rgb(resolve_stroke_rgb(rgb_val, theme.dark)).into()
}

pub fn stroke_hsla(hex: &str, theme: &CanvasTheme) -> Hsla {
    swatch_hsla(parse_hex_rgb(hex), theme)
}

pub struct ActiveTextRender {
    pub editing_id: Option<u64>,
    pub position: Vec2,
    pub content: String,
    pub font_size: f32,
    pub style: Style,
}

pub struct RenderSnapshot {
    pub viewport: Viewport,
    pub elements: Vec<Element>,
    pub selected_ids: Vec<u64>,
    pub hovered_id: Option<u64>,
    pub erasing_ids: Vec<u64>,
    pub eraser_trail: Vec<Vec2>,
    pub snap_guides: Vec<SnapGuide>,
    pub marquee: Option<Rect>,
    pub draft: Option<Element>,
    pub active_text: Option<ActiveTextRender>,
    pub presenting: bool,
    pub show_grid: bool,
    pub theme: CanvasTheme,
}

pub fn canvas_layer(snapshot: RenderSnapshot) -> impl gpui::IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let vp = snapshot.viewport;
            let theme = snapshot.theme;

            // Background fill
            window.paint_quad(fill(bounds, theme.bg));

            if !snapshot.presenting && snapshot.show_grid {
                // Adaptive dot grid + subtle origin crosshair
                paint_dot_grid(bounds, vp, &theme, window);
            }

            let editing_id = snapshot.active_text.as_ref().and_then(|t| t.editing_id);
            let pad_world = 64.0 / vp.zoom.max(0.15);
            let world_tl = vp.screen_to_world(Vec2::new(f32::from(bounds.left()), f32::from(bounds.top())));
            let world_br = vp.screen_to_world(Vec2::new(f32::from(bounds.right()), f32::from(bounds.bottom())));
            let visible_world = Rect::from_points(world_tl, world_br).expand(pad_world);

            // Paint slide frames behind diagram content (hidden while presenting).
            if !snapshot.presenting {
                for el in &snapshot.elements {
                    if matches!(el.kind, ElementKind::Frame { .. })
                        && el.bounds().intersects(visible_world)
                    {
                        let fading = snapshot.erasing_ids.contains(&el.id);
                        paint_element(el, vp, bounds, &theme, fading, window, cx);
                    }
                }
            }

            // Committed non-frame elements (culled to the visible viewport)
            for el in &snapshot.elements {
                if editing_id == Some(el.id) || matches!(el.kind, ElementKind::Frame { .. }) {
                    continue;
                }
                if !el.bounds().intersects(visible_world) {
                    continue;
                }
                let fading = snapshot.erasing_ids.contains(&el.id);
                paint_element(el, vp, bounds, &theme, fading, window, cx);
            }

            if snapshot.presenting {
                return;
            }

            // Subtle hover affordance (tldraw/Excalidraw tactile feel)
            if let Some(hid) = snapshot.hovered_id
                && !snapshot.selected_ids.contains(&hid)
                && editing_id != Some(hid)
                && let Some(el) = snapshot.elements.iter().find(|e| e.id == hid)
            {
                paint_hover_outline(el, vp, &theme, window);
            }

            // Draft shape/stroke preview
            if let Some(draft) = &snapshot.draft {
                paint_element(draft, vp, bounds, &theme, false, window, cx);
            }

            // Smart snapping guides during drag
            if !snapshot.snap_guides.is_empty() {
                paint_snap_guides(bounds, &snapshot.snap_guides, vp, window);
            }

            // Selection outlines + handles
            paint_selection(&snapshot.elements, &snapshot.selected_ids, editing_id, vp, &theme, window);

            // Eraser trail
            if snapshot.eraser_trail.len() >= 2 {
                let mut builder = PathBuilder::stroke(px(10.0));
                for (i, p) in snapshot.eraser_trail.iter().enumerate() {
                    let s = vp.world_to_screen(*p);
                    if i == 0 {
                        builder.move_to(point(px(s.x), px(s.y)));
                    } else {
                        builder.line_to(point(px(s.x), px(s.y)));
                    }
                }
                if let Ok(path) = builder.build() {
                    window.paint_path(path, Hsla { a: 0.25, ..theme.text_muted });
                }
            }

            // Marquee drag box
            if let Some(m) = snapshot.marquee {
                let r = m.normalized();
                let tl = vp.world_to_screen(Vec2::new(r.x, r.y));
                let w = r.w * vp.zoom;
                let h = r.h * vp.zoom;
                window.paint_quad(quad(
                    Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
                    px(2.0),
                    theme.marquee_fill,
                    px(1.25),
                    theme.selection,
                    Default::default(),
                ));
            }

            // Active inline text editor
            if let Some(text) = &snapshot.active_text {
                paint_active_text(text, vp, &theme, window, cx);
            }
        },
    )
    .size_full()
}

fn paint_dot_grid(bounds: Bounds<Pixels>, vp: Viewport, theme: &CanvasTheme, window: &mut Window) {
    let left = f32::from(bounds.left());
    let top = f32::from(bounds.top());
    let right = f32::from(bounds.right());
    let bottom = f32::from(bounds.bottom());
    let view_w = (right - left).max(1.0);
    let view_h = (bottom - top).max(1.0);

    // Pick a clean power-of-2 world spacing so dots stay airy and readable at any zoom/window size.
    if !vp.zoom.is_finite() || vp.zoom <= 0.0 {
        return;
    }
    let mut step_world = 32.0_f32;
    while step_world * vp.zoom < 32.0 {
        step_world *= 2.0;
    }
    while step_world * vp.zoom > 96.0 {
        step_world *= 0.5;
    }
    // Never disappear on large/ultrawide monitors: coarsen step until dot count stays bounded.
    let max_dots = 800.0_f32;
    while ((view_w / (step_world * vp.zoom)) + 2.0) * ((view_h / (step_world * vp.zoom)) + 2.0)
        > max_dots
    {
        step_world *= 2.0;
    }

    let world_min = vp.screen_to_world(Vec2::new(left, top));
    let world_max = vp.screen_to_world(Vec2::new(right, bottom));

    let start_x = (world_min.x / step_world).floor() as i64;
    let end_x = (world_max.x / step_world).ceil() as i64;
    let start_y = (world_min.y / step_world).floor() as i64;
    let end_y = (world_max.y / step_world).ceil() as i64;

    let dot_size = (2.2 * vp.zoom.sqrt()).clamp(2.0, 3.0);
    let half = dot_size * 0.5;

    for gx in start_x..=end_x {
        let sx = (gx as f32 * step_world * vp.zoom + vp.offset.x).round();
        for gy in start_y..=end_y {
            let sy = (gy as f32 * step_world * vp.zoom + vp.offset.y).round();
            window.paint_quad(fill(
                Bounds::new(
                    point(px(sx - half), px(sy - half)),
                    size(px(dot_size), px(dot_size)),
                ),
                theme.grid_dot,
            ));
        }
    }

    let origin = vp.world_to_screen(Vec2::ZERO);
    let arm = 10.0;
    if origin.x >= left - arm
        && origin.x <= right + arm
        && origin.y >= top - arm
        && origin.y <= bottom + arm
    {
        window.paint_quad(fill(
            Bounds::new(
                point(px(origin.x - arm), px(origin.y - 0.5)),
                size(px(arm * 2.0), px(1.0)),
            ),
            theme.origin_axis,
        ));
        window.paint_quad(fill(
            Bounds::new(
                point(px(origin.x - 0.5), px(origin.y - arm)),
                size(px(1.0), px(arm * 2.0)),
            ),
            theme.origin_axis,
        ));
    }
}

/// Simple deterministic hash-noise in [-1.0, 1.0] so rough strokes never flicker.
pub(crate) fn jitter(seed: u64, step: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ step.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x as f64 / u64::MAX as f64) * 2.0 - 1.0) as f32
}

fn add_rough_line(
    builder: &mut PathBuilder,
    a: Vec2,
    b: Vec2,
    vp: Viewport,
    seed: u64,
    amp: f32,
) {
    let len = a.distance(b);
    let seg_amp = amp.min(len * 0.045);
    let mid = Vec2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let inv = if len > 1e-3 { 1.0 / len } else { 0.0 };
    let nx = -dy * inv;
    let ny = dx * inv;

    let ctrl = Vec2::new(
        mid.x + nx * jitter(seed, 1) * seg_amp * 1.4,
        mid.y + ny * jitter(seed, 2) * seg_amp * 1.4,
    );
    let sa = vp.world_to_screen(Vec2::new(
        a.x + jitter(seed, 3) * seg_amp * 0.6,
        a.y + jitter(seed, 4) * seg_amp * 0.6,
    ));
    let sc = vp.world_to_screen(ctrl);
    let sb = vp.world_to_screen(Vec2::new(
        b.x + jitter(seed, 5) * seg_amp * 0.6,
        b.y + jitter(seed, 6) * seg_amp * 0.6,
    ));
    builder.move_to(point(px(sa.x), px(sa.y)));
    builder.curve_to(point(px(sb.x), px(sb.y)), point(px(sc.x), px(sc.y)));
}

/// Draws a hand-drawn rounded rectangle using subtly wobbled edges and rounded corners.
fn add_rough_rounded_rect(
    builder: &mut PathBuilder,
    rect: Rect,
    radius: f32,
    vp: Viewport,
    seed: u64,
    amp: f32,
) {
    let r = rect.normalized();
    let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
    let l = r.left();
    let rt = r.right();
    let t = r.top();
    let b = r.bottom();

    // Helper to append a subtly bowed straight edge without restarting the subpath.
    let seg_edge = |builder: &mut PathBuilder, a: Vec2, z: Vec2, s: u64| {
        let len = a.distance(z);
        let seg_amp = amp.min(len * 0.045);
        let mid = Vec2::new((a.x + z.x) * 0.5, (a.y + z.y) * 0.5);
        let inv = if len > 1e-3 { 1.0 / len } else { 0.0 };
        let nx = -(z.y - a.y) * inv;
        let ny = (z.x - a.x) * inv;
        let ctrl = Vec2::new(
            mid.x + nx * jitter(s, 1) * seg_amp * 1.35,
            mid.y + ny * jitter(s, 2) * seg_amp * 1.35,
        );
        let sc = vp.world_to_screen(ctrl);
        let sz = vp.world_to_screen(Vec2::new(
            z.x + jitter(s, 3) * seg_amp * 0.35,
            z.y + jitter(s, 4) * seg_amp * 0.35,
        ));
        builder.curve_to(point(px(sz.x), px(sz.y)), point(px(sc.x), px(sc.y)));
    };

    let corner = |builder: &mut PathBuilder, c: Vec2, to: Vec2, s: u64| {
        let c_amp = (amp * 0.3).min(rad * 0.12);
        let sc = vp.world_to_screen(Vec2::new(
            c.x + jitter(s, 5) * c_amp,
            c.y + jitter(s, 6) * c_amp,
        ));
        let st = vp.world_to_screen(Vec2::new(
            to.x + jitter(s, 7) * c_amp,
            to.y + jitter(s, 8) * c_amp,
        ));
        builder.curve_to(point(px(st.x), px(st.y)), point(px(sc.x), px(sc.y)));
    };

    let start = vp.world_to_screen(Vec2::new(l + rad, t));
    builder.move_to(point(px(start.x), px(start.y)));

    // Top edge + TR corner
    seg_edge(builder, Vec2::new(l + rad, t), Vec2::new(rt - rad, t), seed);
    if rad > 0.5 {
        corner(
            builder,
            Vec2::new(rt, t),
            Vec2::new(rt, t + rad),
            seed.wrapping_add(11),
        );
    }
    // Right edge + BR corner
    seg_edge(
        builder,
        Vec2::new(rt, t + rad),
        Vec2::new(rt, b - rad),
        seed.wrapping_add(23),
    );
    if rad > 0.5 {
        corner(
            builder,
            Vec2::new(rt, b),
            Vec2::new(rt - rad, b),
            seed.wrapping_add(37),
        );
    }
    // Bottom edge + BL corner
    seg_edge(
        builder,
        Vec2::new(rt - rad, b),
        Vec2::new(l + rad, b),
        seed.wrapping_add(47),
    );
    if rad > 0.5 {
        corner(
            builder,
            Vec2::new(l, b),
            Vec2::new(l, b - rad),
            seed.wrapping_add(59),
        );
    }
    // Left edge + TL corner
    seg_edge(
        builder,
        Vec2::new(l, b - rad),
        Vec2::new(l, t + rad),
        seed.wrapping_add(71),
    );
    if rad > 0.5 {
        corner(
            builder,
            Vec2::new(l, t),
            Vec2::new(l + rad, t),
            seed.wrapping_add(83),
        );
    }
}

/// Subtle diagonal Excalidraw-style hachure (or cross-hatch) lines clipped to `rect`.
fn paint_rect_hachure(
    rect: Rect,
    radius: f32,
    vp: Viewport,
    color: Hsla,
    sw: f32,
    seed: u64,
    cross_hatch: bool,
    window: &mut Window,
) {
    let r = rect.normalized();
    let pad = 3.0;
    if r.w < pad * 3.0 || r.h < pad * 3.0 {
        return;
    }
    let left = r.left() + pad;
    let right = r.right() - pad;
    let top = r.top() + pad;
    let bottom = r.bottom() - pad;
    let w = right - left;
    let h = bottom - top;
    let corner_skip = (radius * 0.65).max(0.0);
    let spacing = (9.0_f32).max(12.0 / vp.zoom.max(0.5));
    if (w + h) / spacing > 120.0 {
        return;
    }

    let mut builder = stroke_builder((sw * 0.52).max(0.8));
    let mut c = spacing * 0.5 + corner_skip;
    let end_c = w + h - corner_skip;
    let mut idx = 0_u64;
    while c < end_c {
        let x1 = left + (c - h).max(0.0);
        let y1 = top + c.min(h);
        let x2 = left + c.min(w);
        let y2 = top + (c - w).max(0.0);
        let s = Vec2::new(x1, y1);
        let e = Vec2::new(x2, y2);
        if s.distance(e) > 2.0 {
            add_rough_line(&mut builder, s, e, vp, seed.wrapping_add(idx * 19 + 300), 1.1);
        }
        if cross_hatch {
            // Mirror across center for classic Excalidraw cross-hatch fill
            let s2 = Vec2::new(left + (right - x1), y1);
            let e2 = Vec2::new(left + (right - x2), y2);
            if s2.distance(e2) > 2.0 {
                add_rough_line(&mut builder, s2, e2, vp, seed.wrapping_add(idx * 23 + 700), 1.0);
            }
        }
        c += spacing;
        idx += 1;
    }
    if let Ok(path) = builder.build() {
        window.paint_path(
            path,
            Hsla {
                a: color.a * 0.28,
                ..color
            },
        );
    }
}

fn paint_snap_guides(
    bounds: Bounds<Pixels>,
    guides: &[SnapGuide],
    vp: Viewport,
    window: &mut Window,
) {
    let color: Hsla = rgb(0xe64980).alpha(0.75).into();
    let left = f32::from(bounds.left());
    let top = f32::from(bounds.top());
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    for g in guides {
        if g.vertical {
            let sx = vp.world_to_screen(Vec2::new(g.pos, 0.0)).x;
            window.paint_quad(fill(
                Bounds::new(point(px(sx - 0.5), px(top)), size(px(1.0), px(h))),
                color,
            ));
        } else {
            let sy = vp.world_to_screen(Vec2::new(0.0, g.pos)).y;
            window.paint_quad(fill(
                Bounds::new(point(px(left), px(sy - 0.5)), size(px(w), px(1.0))),
                color,
            ));
        }
    }
}

fn paint_element(
    el: &Element,
    vp: Viewport,
    view_bounds: Bounds<Pixels>,
    theme: &CanvasTheme,
    fading_erase: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let base = stroke_hsla(&el.style.stroke_color, theme);
    let op = el.style.opacity.clamp(0.1, 1.0) * if fading_erase { 0.25 } else { 1.0 };
    let color = Hsla {
        a: base.a * op,
        ..base
    };
    let fill_color = Hsla {
        a: color.a * match el.style.fill_style {
            FillStyle::Solid => if theme.dark { 0.34 } else { 0.28 },
            FillStyle::Hachure | FillStyle::CrossHatch => if theme.dark { 0.14 } else { 0.09 },
        },
        ..color
    };
    let sw = (el.style.stroke_width * vp.zoom).max(1.0);
    let rough = el.style.rough;
    let stroke_style = el.style.stroke_style;
    let seed = el.id.wrapping_add(17);

    match &el.kind {
        ElementKind::Rect { rect } => {
            let r = rect.normalized();
            let tl = vp.world_to_screen(Vec2::new(r.x, r.y));
            let w = r.w * vp.zoom;
            let h = r.h * vp.zoom;
            let world_rad = if el.style.rounded {
                r.corner_radius()
            } else {
                0.0
            };
            let radius = world_rad * vp.zoom;

            if el.style.filled {
                window.paint_quad(quad(
                    Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
                    px(radius),
                    fill_color,
                    px(0.0),
                    gpui::transparent_black(),
                    Default::default(),
                ));
                if el.style.fill_style != FillStyle::Solid && vp.zoom >= 0.4 {
                    paint_rect_hachure(
                        r,
                        world_rad,
                        vp,
                        color,
                        sw,
                        seed,
                        el.style.fill_style == FillStyle::CrossHatch,
                        window,
                    );
                }
            }

            if (rough || stroke_style != StrokeStyle::Solid) && r.w > 2.0 && r.h > 2.0 {
                let passes: u64 = if rough && stroke_style == StrokeStyle::Solid && vp.zoom >= 0.5 {
                    2
                } else {
                    1
                };
                let amp = if rough { 2.1 } else { 0.0 };
                for pass in 0..passes {
                    let mut builder = stroke_builder_styled(
                        if pass == 0 { sw } else { (sw * 0.65).max(0.8) },
                        stroke_style,
                    );
                    add_rough_rounded_rect(
                        &mut builder,
                        r,
                        world_rad,
                        vp,
                        seed.wrapping_add(pass * 97),
                        amp,
                    );
                    if let Ok(path) = builder.build() {
                        let c = if pass == 0 {
                            color
                        } else {
                            Hsla { a: color.a * 0.55, ..color }
                        };
                        window.paint_path(path, c);
                    }
                }
            } else {
                window.paint_quad(quad(
                    Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
                    px(radius),
                    gpui::transparent_black(),
                    px(sw),
                    color,
                    Default::default(),
                ));
            }
        }
        ElementKind::Diamond { rect } => {
            let r = rect.normalized();
            if r.w < 1.0 || r.h < 1.0 {
                return;
            }
            let cx_w = r.x + r.w * 0.5;
            let cy_w = r.y + r.h * 0.5;
            let verts = [
                Vec2::new(cx_w, r.top()),
                Vec2::new(r.right(), cy_w),
                Vec2::new(cx_w, r.bottom()),
                Vec2::new(r.left(), cy_w),
            ];
            if el.style.filled {
                let mut fb = PathBuilder::fill();
                for (i, v) in verts.iter().enumerate() {
                    let s = vp.world_to_screen(*v);
                    if i == 0 {
                        fb.move_to(point(px(s.x), px(s.y)));
                    } else {
                        fb.line_to(point(px(s.x), px(s.y)));
                    }
                }
                fb.close();
                if let Ok(p) = fb.build() {
                    window.paint_path(p, fill_color);
                }
            }
            let passes: u64 = if rough && stroke_style == StrokeStyle::Solid && vp.zoom >= 0.5 {
                2
            } else {
                1
            };
            for pass in 0..passes {
                let mut builder = stroke_builder_styled(
                    if pass == 0 { sw } else { (sw * 0.65).max(0.8) },
                    stroke_style,
                );
                if rough {
                    for i in 0..4 {
                        add_rough_line(
                            &mut builder,
                            verts[i],
                            verts[(i + 1) % 4],
                            vp,
                            seed.wrapping_add(pass * 89 + i as u64 * 17),
                            1.8,
                        );
                    }
                } else {
                    for (i, v) in verts.iter().enumerate() {
                        let s = vp.world_to_screen(*v);
                        if i == 0 {
                            builder.move_to(point(px(s.x), px(s.y)));
                        } else {
                            builder.line_to(point(px(s.x), px(s.y)));
                        }
                    }
                    builder.close();
                }
                if let Ok(p) = builder.build() {
                    let c = if pass == 0 {
                        color
                    } else {
                        Hsla { a: color.a * 0.55, ..color }
                    };
                    window.paint_path(p, c);
                }
            }
        }
        ElementKind::Ellipse { rect } => {
            let r = rect.normalized();
            if r.w < 0.5 || r.h < 0.5 {
                return;
            }
            if el.style.filled {
                let mut builder = PathBuilder::fill();
                add_ellipse_path(&mut builder, r, vp, None);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, fill_color);
                }
            }
            if rough {
                let passes: u64 = if stroke_style == StrokeStyle::Solid && vp.zoom >= 0.5 {
                    2
                } else {
                    1
                };
                for pass in 0..passes {
                    let mut builder = stroke_builder_styled(
                        if pass == 0 { sw } else { (sw * 0.65).max(0.8) },
                        stroke_style,
                    );
                    add_ellipse_path(&mut builder, r, vp, Some(seed.wrapping_add(pass * 53)));
                    if let Ok(path) = builder.build() {
                        let c = if pass == 0 {
                            color
                        } else {
                            Hsla { a: color.a * 0.55, ..color }
                        };
                        window.paint_path(path, c);
                    }
                }
            } else {
                let mut builder = stroke_builder_styled(sw, stroke_style);
                add_ellipse_path(&mut builder, r, vp, None);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
            }
        }
        ElementKind::Freehand { points } => {
            if points.is_empty() {
                return;
            }
            if points.len() == 1 {
                let p = vp.world_to_screen(points[0]);
                let rad = sw * 0.5;
                window.paint_quad(quad(
                    Bounds::new(point(px(p.x - rad), px(p.y - rad)), size(px(sw), px(sw))),
                    px(rad),
                    color,
                    px(0.0),
                    gpui::transparent_black(),
                    Default::default(),
                ));
                return;
            }

            let mut builder = stroke_builder_styled(sw, stroke_style);
            let p0 = vp.world_to_screen(points[0]);
            builder.move_to(point(px(p0.x), px(p0.y)));
            for win in points.windows(2) {
                let a = vp.world_to_screen(win[0]);
                let b = vp.world_to_screen(win[1]);
                let mid_x = (a.x + b.x) * 0.5;
                let mid_y = (a.y + b.y) * 0.5;
                builder.curve_to(point(px(mid_x), px(mid_y)), point(px(a.x), px(a.y)));
            }
            if let Some(last) = points.last() {
                let pl = vp.world_to_screen(*last);
                builder.line_to(point(px(pl.x), px(pl.y)));
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        ElementKind::Arrow {
            start,
            end,
            arrow_start,
            arrowhead,
        } => {
            let s = vp.world_to_screen(*start);
            let e = vp.world_to_screen(*end);
            if s.distance(e) < 0.5 {
                return;
            }
            if rough {
                let mut builder = stroke_builder_styled(sw, stroke_style);
                add_rough_line(&mut builder, *start, *end, vp, seed, 2.2);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
                let mut hb = stroke_builder(sw);
                if *arrow_start
                    && let Some((p1, p2)) = arrowhead_points(*end, *start, el.style.stroke_width)
                {
                    add_rough_line(&mut hb, p1, *start, vp, seed.wrapping_add(31), 1.0);
                    add_rough_line(&mut hb, p2, *start, vp, seed.wrapping_add(43), 1.0);
                }
                if *arrowhead
                    && let Some((p1, p2)) = arrowhead_points(*start, *end, el.style.stroke_width)
                {
                    add_rough_line(&mut hb, p1, *end, vp, seed.wrapping_add(11), 1.0);
                    add_rough_line(&mut hb, p2, *end, vp, seed.wrapping_add(23), 1.0);
                }
                if let Ok(path) = hb.build() {
                    window.paint_path(path, color);
                }
            } else {
                let mut builder = stroke_builder_styled(sw, stroke_style);
                builder.move_to(point(px(s.x), px(s.y)));
                builder.line_to(point(px(e.x), px(e.y)));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
                let mut hb = stroke_builder(sw);
                if *arrow_start
                    && let Some((p1, p2)) = arrowhead_points(*end, *start, el.style.stroke_width)
                {
                    let sp1 = vp.world_to_screen(p1);
                    let sp2 = vp.world_to_screen(p2);
                    hb.move_to(point(px(sp1.x), px(sp1.y)));
                    hb.line_to(point(px(s.x), px(s.y)));
                    hb.line_to(point(px(sp2.x), px(sp2.y)));
                }
                if *arrowhead
                    && let Some((p1, p2)) = arrowhead_points(*start, *end, el.style.stroke_width)
                {
                    let sp1 = vp.world_to_screen(p1);
                    let sp2 = vp.world_to_screen(p2);
                    hb.move_to(point(px(sp1.x), px(sp1.y)));
                    hb.line_to(point(px(e.x), px(e.y)));
                    hb.line_to(point(px(sp2.x), px(sp2.y)));
                }
                if let Ok(path) = hb.build() {
                    window.paint_path(path, color);
                }
            }
        }
        ElementKind::Text {
            position,
            content,
            font_size,
        } => {
            paint_multiline_text(
                *position,
                content,
                *font_size,
                el.style.font_family,
                color,
                vp,
                view_bounds,
                window,
                cx,
            );
        }
        ElementKind::Frame { rect, title } => {
            paint_frame(*rect, title, vp, theme, window, cx);
        }
    }
}

fn paint_frame(
    rect: Rect,
    title: &str,
    vp: Viewport,
    theme: &CanvasTheme,
    window: &mut Window,
    cx: &mut App,
) {
    let r = rect.normalized();
    let tl = vp.world_to_screen(Vec2::new(r.x, r.y));
    let w = r.w * vp.zoom;
    let h = r.h * vp.zoom;
    let border_color = Hsla {
        a: if theme.dark { 0.42 } else { 0.34 },
        ..theme.text_muted
    };
    let fill_tint = Hsla {
        a: if theme.dark { 0.04 } else { 0.025 },
        ..theme.selection
    };
    let radius = (12.0 * vp.zoom).min(w.min(h) * 0.15).max(4.0);

    window.paint_quad(quad(
        Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
        px(radius),
        fill_tint,
        px(1.5),
        border_color,
        Default::default(),
    ));

    if !title.is_empty() {
        let fs = px((13.0 * vp.zoom.clamp(0.75, 1.35)).max(10.0));
        let lh = fs * 1.3;
        let run = TextRun {
            len: title.len(),
            font: font("sans-serif"),
            color: theme.text_muted,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(title.to_string().into(), fs, &[run], None);
        let y = px(tl.y) - lh - px(4.0);
        let _ = shaped.paint(point(px(tl.x + 2.0), y), lh, TextAlign::Left, None, window, cx);
    }
}

fn stroke_builder(width: f32) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }))
}

fn stroke_builder_styled(width: f32, style: StrokeStyle) -> PathBuilder {
    let b = stroke_builder(width);
    match style {
        StrokeStyle::Solid => b,
        StrokeStyle::Dashed => b.dash_array(&[px(width * 3.8 + 3.0), px(width * 2.2 + 2.0)]),
        StrokeStyle::Dotted => b.dash_array(&[px((width * 0.5).max(1.0)), px(width * 2.2 + 2.0)]),
    }
}

fn add_ellipse_path(builder: &mut PathBuilder, rect: Rect, vp: Viewport, rough_seed: Option<u64>) {
    let r = rect.normalized();
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let rx = r.w * 0.5;
    let ry = r.h * 0.5;

    if let Some(seed) = rough_seed {
        // Smooth closed Catmull-Rom spline converted to cubic Béziers (like Rough.js / Excalidraw).
        let n = 12_usize;
        let amp = 0.018_f32;
        let cx_off = jitter(seed, 101) * 1.1;
        let cy_off = jitter(seed, 102) * 1.1;
        let phase = jitter(seed, 103) * 0.25;
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let angle = phase + (i as f32 / n as f32) * std::f32::consts::TAU;
            let rad_wobble = 1.0 + jitter(seed, i as u64 * 3) * amp;
            let wx = cx + cx_off + angle.cos() * rx * rad_wobble;
            let wy = cy + cy_off + angle.sin() * ry * rad_wobble;
            pts.push(vp.world_to_screen(Vec2::new(wx, wy)));
        }

        builder.move_to(point(px(pts[0].x), px(pts[0].y)));
        for i in 0..n {
            let p0 = pts[(i + n - 1) % n];
            let p1 = pts[i];
            let p2 = pts[(i + 1) % n];
            let p3 = pts[(i + 2) % n];
            let cp1 = point(
                px(p1.x + (p2.x - p0.x) / 6.0),
                px(p1.y + (p2.y - p0.y) / 6.0),
            );
            let cp2 = point(
                px(p2.x - (p3.x - p1.x) / 6.0),
                px(p2.y - (p3.y - p1.y) / 6.0),
            );
            builder.cubic_bezier_to(point(px(p2.x), px(p2.y)), cp1, cp2);
        }
        builder.close();
        return;
    }

    let k = 0.552_284_7_f32;
    let ox = rx * k;
    let oy = ry * k;

    let pt = |x: f32, y: f32| {
        let s = vp.world_to_screen(Vec2::new(x, y));
        point(px(s.x), px(s.y))
    };

    builder.move_to(pt(cx + rx, cy));
    builder.cubic_bezier_to(pt(cx, cy + ry), pt(cx + rx, cy + oy), pt(cx + ox, cy + ry));
    builder.cubic_bezier_to(pt(cx - rx, cy), pt(cx - ox, cy + ry), pt(cx - rx, cy + oy));
    builder.cubic_bezier_to(pt(cx, cy - ry), pt(cx - rx, cy - oy), pt(cx - ox, cy - ry));
    builder.cubic_bezier_to(pt(cx + rx, cy), pt(cx + ox, cy - ry), pt(cx + rx, cy - oy));
    builder.close();
}

fn paint_multiline_text(
    position: Vec2,
    content: &str,
    font_size_world: f32,
    family: FontFamily,
    color: Hsla,
    vp: Viewport,
    view_bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let screen_fs = font_size_world * vp.zoom;
    if screen_fs < 2.5 {
        return;
    }
    let font_size = px(screen_fs.clamp(3.0, 220.0));
    let line_height =
        px((font_size_world * (TEXT_LINE_HEIGHT / TEXT_FONT_SIZE) * vp.zoom).clamp(4.0, 280.0));
    let text_font = font(family.gpui_name());
    let origin = vp.world_to_screen(position);
    let view_top = view_bounds.top();
    let view_bottom = view_bounds.bottom();

    for (i, line_str) in content.split('\n').enumerate() {
        if line_str.is_empty() {
            continue;
        }
        let y = px(origin.y) + line_height * i as f32;
        if y + line_height < view_top || y > view_bottom {
            continue;
        }
        let key = ShapedLineKey {
            text: line_str.to_string(),
            family: match family {
                FontFamily::Hand => 0,
                FontFamily::Sans => 1,
                FontFamily::Mono => 2,
            },
            font_size_q: (f32::from(font_size) * 10.0).round() as i32,
            h: color.h.to_bits(),
            s: color.s.to_bits(),
            l: color.l.to_bits(),
            a: color.a.to_bits(),
        };
        let shaped = SHAPED_LINE_CACHE.with(|cache| {
            let mut map = cache.borrow_mut();
            if let Some(existing) = map.get(&key) {
                return existing.clone();
            }
            let run = TextRun {
                len: line_str.len(),
                font: text_font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(line_str.to_string().into(), font_size, &[run], None);
            if map.len() >= MAX_SHAPED_LINE_CACHE {
                map.clear();
            }
            map.insert(key, line.clone());
            line
        });
        let _ = shaped.paint(
            point(px(origin.x), y),
            line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

fn paint_active_text(
    text: &ActiveTextRender,
    vp: Viewport,
    theme: &CanvasTheme,
    window: &mut Window,
    cx: &mut App,
) {
    let color = stroke_hsla(&text.style.stroke_color, theme);
    let font_size = px((text.font_size * vp.zoom).clamp(8.0, 220.0));
    let line_height =
        px((text.font_size * (TEXT_LINE_HEIGHT / TEXT_FONT_SIZE) * vp.zoom).clamp(10.0, 280.0));
    let origin = vp.world_to_screen(text.position);
    let text_font = font(text.style.font_family.gpui_name());

    let lines: Vec<&str> = text.content.split('\n').collect();
    let mut max_w = 120.0 * vp.zoom;
    let mut caret_x = px(origin.x);
    let last_idx = lines.len().saturating_sub(1);
    let caret_y = px(origin.y) + line_height * last_idx as f32;

    let mut shaped_lines = Vec::with_capacity(lines.len());
    for (i, line_str) in lines.iter().enumerate() {
        if line_str.is_empty() {
            shaped_lines.push(None);
            continue;
        }
        let run = TextRun {
            len: line_str.len(),
            font: text_font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line((*line_str).to_string().into(), font_size, &[run], None);
        max_w = max_w.max(f32::from(shaped.width) + 12.0);
        if i == last_idx {
            caret_x = px(origin.x) + shaped.x_for_index(line_str.len());
        }
        shaped_lines.push(Some(shaped));
    }

    let box_h = line_height * lines.len().max(1) as f32 + px(8.0);
    let pad = 6.0;
    window.paint_quad(quad(
        Bounds::new(
            point(px(origin.x - pad), px(origin.y - 4.0)),
            size(px(max_w + pad * 2.0), box_h),
        ),
        px(6.0),
        Hsla {
            a: 0.08,
            ..theme.selection
        },
        px(1.5),
        theme.selection,
        Default::default(),
    ));

    for (i, shaped_opt) in shaped_lines.into_iter().enumerate() {
        if let Some(shaped) = shaped_opt {
            let y = px(origin.y) + line_height * i as f32;
            let _ = shaped.paint(
                point(px(origin.x), y),
                line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    }

    window.paint_quad(fill(
        Bounds::new(
            point(caret_x + px(1.0), caret_y + px(2.0)),
            size(px(2.0), line_height - px(4.0)),
        ),
        theme.selection,
    ));
}

fn paint_hover_outline(el: &Element, vp: Viewport, theme: &CanvasTheme, window: &mut Window) {
    let pad = selection_pad_world(vp) * 0.65;
    let b = el.bounds().expand(pad);
    let tl = vp.world_to_screen(Vec2::new(b.left(), b.top()));
    let w = b.w * vp.zoom;
    let h = b.h * vp.zoom;
    window.paint_quad(quad(
        Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
        px(4.0),
        gpui::transparent_black(),
        px(1.25),
        theme.hover_outline,
        Default::default(),
    ));
}

fn paint_selection(
    elements: &[Element],
    selected_ids: &[u64],
    editing_id: Option<u64>,
    vp: Viewport,
    theme: &CanvasTheme,
    window: &mut Window,
) {
    let visible: Vec<&Element> = elements
        .iter()
        .filter(|e| selected_ids.contains(&e.id) && editing_id != Some(e.id))
        .collect();

    if visible.is_empty() {
        return;
    }

    let pad_world = selection_pad_world(vp);
    let handle_fill: Hsla = if theme.dark {
        rgb(0x1b1b22).into()
    } else {
        rgb(0xffffff).into()
    };

    if visible.len() == 1 {
        let el = visible[0];
        let is_arrow = matches!(el.kind, ElementKind::Arrow { .. });
        let outline_color = if el.locked {
            theme.text_muted
        } else {
            theme.selection
        };
        if !is_arrow {
            let b = el.bounds().expand(pad_world);
            let tl = vp.world_to_screen(Vec2::new(b.left(), b.top()));
            let w = b.w * vp.zoom;
            let h = b.h * vp.zoom;
            window.paint_quad(quad(
                Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
                px(3.0),
                gpui::transparent_black(),
                px(1.5),
                outline_color,
                Default::default(),
            ));
        }
        // Locked elements omit resize handles so they feel unmistakably locked.
        if !el.locked {
            let hs = if is_arrow { 10.0 } else { 8.0 };
            let half = hs * 0.5;
            let radius = if is_arrow { half } else { 2.5 };
            for (_, pos) in handle_positions(el, pad_world) {
                let sp = vp.world_to_screen(pos);
                window.paint_quad(quad(
                    Bounds::new(point(px(sp.x - half), px(sp.y - half)), size(px(hs), px(hs))),
                    px(radius),
                    handle_fill,
                    px(1.75),
                    theme.selection,
                    Default::default(),
                ));
            }
        }
        return;
    }

    // Multi-selection: light per-item outline + dashed group bounding box.
    let mut union = visible[0].bounds();
    for el in &visible {
        union = union.union(el.bounds());
        let b = el.bounds().expand(pad_world * 0.5);
        let tl = vp.world_to_screen(Vec2::new(b.left(), b.top()));
        let w = b.w * vp.zoom;
        let h = b.h * vp.zoom;
        window.paint_quad(quad(
            Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
            px(3.0),
            gpui::transparent_black(),
            px(1.0),
            Hsla {
                a: 0.45,
                ..theme.selection
            },
            Default::default(),
        ));
    }

    let b = union.expand(pad_world);
    let tl = vp.world_to_screen(Vec2::new(b.left(), b.top()));
    let br = vp.world_to_screen(Vec2::new(b.right(), b.bottom()));
    let mut builder = PathBuilder::stroke(px(1.5)).dash_array(&[px(5.0), px(4.0)]);
    builder.move_to(point(px(tl.x), px(tl.y)));
    builder.line_to(point(px(br.x), px(tl.y)));
    builder.line_to(point(px(br.x), px(br.y)));
    builder.line_to(point(px(tl.x), px(br.y)));
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, theme.selection);
    }
}
