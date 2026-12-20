use gpui::{
    App, Bounds, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, StrokeOptions, TextAlign,
    TextRun, Window, canvas, fill, font, point, px, quad, rgb, size,
};

use crate::geometry::{Rect, Vec2, Viewport};
use crate::io::arrowhead_points;
use crate::scene::{
    Element, ElementKind, Style, TEXT_FONT_SIZE, TEXT_LINE_HEIGHT, parse_hex_rgb,
};

#[derive(Debug, Clone, Copy)]
pub struct CanvasTheme {
    pub dark: bool,
    pub bg_hex: &'static str,
    pub bg: Hsla,
    pub grid_dot: Hsla,
    pub origin_axis: Hsla,
    pub panel_bg: Hsla,
    pub panel_border: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub selection: Hsla,
}

impl CanvasTheme {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg_hex: "#16171b",
            bg: rgb(0x16171b).into(),
            grid_dot: rgb(0x3a3f4b).alpha(0.65).into(),
            origin_axis: rgb(0x60a5fa).alpha(0.28).into(),
            panel_bg: rgb(0x202229).alpha(0.94).into(),
            panel_border: rgb(0x343844).into(),
            surface_hover: rgb(0x2c303a).into(),
            surface_active: rgb(0x3b82f6).alpha(0.22).into(),
            text: rgb(0xe6e9f0).into(),
            text_muted: rgb(0x939ab0).into(),
            accent: rgb(0x60a5fa).into(),
            selection: rgb(0x60a5fa).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg_hex: "#f8f9fb",
            bg: rgb(0xf8f9fb).into(),
            grid_dot: rgb(0xcbd5e1).alpha(0.85).into(),
            origin_axis: rgb(0x2563eb).alpha(0.25).into(),
            panel_bg: rgb(0xffffff).alpha(0.95).into(),
            panel_border: rgb(0xe2e8f0).into(),
            surface_hover: rgb(0xf1f5f9).into(),
            surface_active: rgb(0x2563eb).alpha(0.14).into(),
            text: rgb(0x0f172a).into(),
            text_muted: rgb(0x64748b).into(),
            accent: rgb(0x2563eb).into(),
            selection: rgb(0x2563eb).into(),
        }
    }
}

pub fn stroke_hsla(hex: &str, theme: &CanvasTheme) -> Hsla {
    let val = parse_hex_rgb(hex);
    // Keep default "Ink" legible when toggling between dark and light backgrounds.
    if !theme.dark && val == 0xe6e9f0 {
        rgb(0x1e293b).into()
    } else if theme.dark && val == 0x1e293b {
        rgb(0xe6e9f0).into()
    } else {
        rgb(val).into()
    }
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
    pub selected_id: Option<u64>,
    pub draft: Option<Element>,
    pub active_text: Option<ActiveTextRender>,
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

            // Dot grid + origin marker
            paint_dot_grid(bounds, vp, &theme, window);

            // Committed elements (skip the text element currently being inline-edited)
            let editing_id = snapshot.active_text.as_ref().and_then(|t| t.editing_id);
            for el in &snapshot.elements {
                if editing_id == Some(el.id) {
                    continue;
                }
                paint_element(el, vp, &theme, window, cx);
            }

            // Draft shape/stroke preview
            if let Some(draft) = &snapshot.draft {
                paint_element(draft, vp, &theme, window, cx);
            }

            // Selection highlight frame
            if let Some(sel_id) = snapshot.selected_id
                && editing_id != Some(sel_id)
                && let Some(el) = snapshot.elements.iter().find(|e| e.id == sel_id)
            {
                paint_selection_box(el, vp, &theme, window);
            }

            // Active inline text editor
            if let Some(text) = &snapshot.active_text {
                paint_active_text(text, vp, &theme, window, cx);
            }
        },
    )
}

fn paint_dot_grid(bounds: Bounds<Pixels>, vp: Viewport, theme: &CanvasTheme, window: &mut Window) {
    let mut step_world = 32.0_f32;
    while step_world * vp.zoom < 18.0 {
        step_world *= 2.0;
    }
    while step_world * vp.zoom > 96.0 {
        step_world *= 0.5;
    }

    let left = f32::from(bounds.left());
    let top = f32::from(bounds.top());
    let right = f32::from(bounds.right());
    let bottom = f32::from(bounds.bottom());

    let world_min = vp.screen_to_world(Vec2::new(left, top));
    let world_max = vp.screen_to_world(Vec2::new(right, bottom));

    let start_x = (world_min.x / step_world).floor() as i64;
    let end_x = (world_max.x / step_world).ceil() as i64;
    let start_y = (world_min.y / step_world).floor() as i64;
    let end_y = (world_max.y / step_world).ceil() as i64;

    // Guard against absurd counts on huge screens or extreme zoom.
    if (end_x - start_x) * (end_y - start_y) > 8000 {
        return;
    }

    let dot_size = (2.0 * vp.zoom.sqrt()).clamp(1.5, 3.0);
    let half = dot_size * 0.5;
    let corner = px(half);

    for gx in start_x..=end_x {
        let sx = gx as f32 * step_world * vp.zoom + vp.offset.x;
        for gy in start_y..=end_y {
            let sy = gy as f32 * step_world * vp.zoom + vp.offset.y;
            window.paint_quad(quad(
                Bounds::new(
                    point(px(sx - half), px(sy - half)),
                    size(px(dot_size), px(dot_size)),
                ),
                corner,
                theme.grid_dot,
                px(0.0),
                gpui::transparent_black(),
                Default::default(),
            ));
        }
    }

    // Subtle origin crosshair at world (0, 0)
    let origin = vp.world_to_screen(Vec2::ZERO);
    let arm = 12.0;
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

fn paint_element(
    el: &Element,
    vp: Viewport,
    theme: &CanvasTheme,
    window: &mut Window,
    cx: &mut App,
) {
    let color = stroke_hsla(&el.style.stroke_color, theme);
    let fill_color = Hsla {
        a: color.a * 0.2,
        ..color
    };
    let sw = (el.style.stroke_width * vp.zoom).max(1.0);

    match &el.kind {
        ElementKind::Rect { rect } => {
            let r = rect.normalized();
            let tl = vp.world_to_screen(Vec2::new(r.x, r.y));
            let w = r.w * vp.zoom;
            let h = r.h * vp.zoom;
            let radius = (6.0 * vp.zoom).min(w.min(h) * 0.5).max(0.0);
            window.paint_quad(quad(
                Bounds::new(point(px(tl.x), px(tl.y)), size(px(w), px(h))),
                px(radius),
                if el.style.filled {
                    fill_color
                } else {
                    gpui::transparent_black()
                },
                px(sw),
                color,
                Default::default(),
            ));
        }
        ElementKind::Ellipse { rect } => {
            let r = rect.normalized();
            if r.w < 0.5 || r.h < 0.5 {
                return;
            }
            if el.style.filled {
                let mut builder = PathBuilder::fill();
                add_ellipse_path(&mut builder, r, vp);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, fill_color);
                }
            }
            let mut builder = stroke_builder(sw);
            add_ellipse_path(&mut builder, r, vp);
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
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

            let mut builder = stroke_builder(sw);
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
            arrowhead,
        } => {
            let s = vp.world_to_screen(*start);
            let e = vp.world_to_screen(*end);
            if s.distance(e) < 0.5 {
                return;
            }
            let mut builder = stroke_builder(sw);
            builder.move_to(point(px(s.x), px(s.y)));
            builder.line_to(point(px(e.x), px(e.y)));
            if *arrowhead && let Some((p1, p2)) = arrowhead_points(*start, *end, el.style.stroke_width) {
                let sp1 = vp.world_to_screen(p1);
                let sp2 = vp.world_to_screen(p2);
                builder.move_to(point(px(sp1.x), px(sp1.y)));
                builder.line_to(point(px(e.x), px(e.y)));
                builder.line_to(point(px(sp2.x), px(sp2.y)));
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        ElementKind::Text {
            position,
            content,
            font_size,
        } => {
            paint_multiline_text(*position, content, *font_size, color, vp, window, cx);
        }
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

fn add_ellipse_path(builder: &mut PathBuilder, rect: Rect, vp: Viewport) {
    let r = rect.normalized();
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let rx = r.w * 0.5;
    let ry = r.h * 0.5;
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
    color: Hsla,
    vp: Viewport,
    window: &mut Window,
    cx: &mut App,
) {
    let font_size = px((font_size_world * vp.zoom).clamp(6.0, 220.0));
    let line_height = px((font_size_world * (TEXT_LINE_HEIGHT / TEXT_FONT_SIZE) * vp.zoom).clamp(8.0, 280.0));
    let text_font = font("sans-serif");
    let origin = vp.world_to_screen(position);

    for (i, line_str) in content.split('\n').enumerate() {
        if line_str.is_empty() {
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
            .shape_line(line_str.to_string().into(), font_size, &[run], None);
        let y = px(origin.y) + line_height * i as f32;
        let _ = shaped.paint(point(px(origin.x), y), line_height, TextAlign::Left, None, window, cx);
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
    let line_height = px((text.font_size * (TEXT_LINE_HEIGHT / TEXT_FONT_SIZE) * vp.zoom).clamp(10.0, 280.0));
    let origin = vp.world_to_screen(text.position);
    let text_font = font("sans-serif");

    let lines: Vec<&str> = text.content.split('\n').collect();
    let mut max_w = 120.0 * vp.zoom;
    let mut caret_x = px(origin.x);
    let last_idx = lines.len().saturating_sub(1);
    let caret_y = px(origin.y) + line_height * last_idx as f32;

    // Shape each line once to measure box width and find the caret position on the last line.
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
        px(4.0),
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
            let _ = shaped.paint(point(px(origin.x), y), line_height, TextAlign::Left, None, window, cx);
        }
    }

    // Caret
    window.paint_quad(fill(
        Bounds::new(point(caret_x + px(1.0), caret_y + px(2.0)), size(px(2.0), line_height - px(4.0))),
        theme.selection,
    ));
}

fn paint_selection_box(el: &Element, vp: Viewport, theme: &CanvasTheme, window: &mut Window) {
    let pad_world = 8.0 / vp.zoom.max(0.25);
    let b = el.bounds().expand(pad_world);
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

    // Corner handles (visual indicators)
    let hs = 7.0;
    let half = hs * 0.5;
    for (cx, cy) in [(tl.x, tl.y), (br.x, tl.y), (br.x, br.y), (tl.x, br.y)] {
        window.paint_quad(quad(
            Bounds::new(point(px(cx - half), px(cy - half)), size(px(hs), px(hs))),
            px(2.0),
            theme.panel_bg,
            px(1.5),
            theme.selection,
            Default::default(),
        ));
    }
}
