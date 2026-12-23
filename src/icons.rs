use gpui::{
    Bounds, Hsla, IntoElement, LineCap, LineJoin, ParentElement, PathBuilder, PathStyle,
    StrokeOptions, Styled, canvas, div, point, px, quad, size,
};

use crate::scene::Tool;

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Tool(Tool),
    Lock(bool),
    Undo,
    Redo,
    Paste,
    Copy,
    Cut,
    Duplicate,
    Trash,
    Save,
    ExportSvg,
    ExportPdf,
    Sun,
    Moon,
    Menu,
    LayerBack,
    LayerFront,
    StrokeThin,
    StrokeBold,
    StrokeHeavy,
    SloppyClean,
    SloppySketch,
    LinePlain,
    LineArrow,
    BgNone,
    BgFill,
    BgCross,
    BgSolid,
    StrokeDash,
    StrokeDot,
    EdgeSharp,
    EdgeRound,
    Grid,
    Group,
    Ungroup,
    Help,
    Minus,
    Plus,
    Play,
    ChevronLeft,
    ChevronRight,
    Close,
}

fn stroke(width: f32) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }))
}

pub fn icon(kind: Icon, px_size: f32, color: Hsla) -> impl IntoElement {
    div().w(px(px_size)).h(px(px_size)).flex_shrink_0().child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let x = f32::from(bounds.left());
                let y = f32::from(bounds.top());
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                let pt = |fx: f32, fy: f32| point(px(x + w * fx), px(y + h * fy));
                let sw = (px_size / 11.5).clamp(1.2, 2.2);

                match kind {
                    Icon::Tool(Tool::Hand) => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.28, 0.56));
                        b.line_to(pt(0.28, 0.30));
                        b.move_to(pt(0.44, 0.50));
                        b.line_to(pt(0.44, 0.16));
                        b.move_to(pt(0.60, 0.50));
                        b.line_to(pt(0.60, 0.20));
                        b.move_to(pt(0.74, 0.54));
                        b.line_to(pt(0.74, 0.34));
                        b.move_to(pt(0.16, 0.48));
                        b.line_to(pt(0.30, 0.72));
                        b.curve_to(pt(0.72, 0.72), pt(0.50, 0.90));
                        b.line_to(pt(0.76, 0.52));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Select) => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.22, 0.14));
                        b.line_to(pt(0.22, 0.80));
                        b.line_to(pt(0.41, 0.62));
                        b.line_to(pt(0.58, 0.86));
                        b.line_to(pt(0.69, 0.79));
                        b.line_to(pt(0.52, 0.55));
                        b.line_to(pt(0.79, 0.52));
                        b.close();
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Rect) => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.14, 0.20), size(px(w * 0.72), px(h * 0.60))),
                            px(px_size * 0.14),
                            gpui::transparent_black(),
                            px(sw),
                            color,
                            Default::default(),
                        ));
                    }
                    Icon::Tool(Tool::Diamond) => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.50, 0.14));
                        b.line_to(pt(0.86, 0.50));
                        b.line_to(pt(0.50, 0.86));
                        b.line_to(pt(0.14, 0.50));
                        b.close();
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Eraser) => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.18, 0.62));
                        b.line_to(pt(0.56, 0.24));
                        b.line_to(pt(0.82, 0.50));
                        b.line_to(pt(0.52, 0.80));
                        b.line_to(pt(0.28, 0.80));
                        b.close();
                        b.move_to(pt(0.42, 0.38));
                        b.line_to(pt(0.68, 0.64));
                        b.move_to(pt(0.24, 0.84));
                        b.line_to(pt(0.86, 0.84));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Ellipse) => {
                        let cx = x + w * 0.5;
                        let cy = y + h * 0.5;
                        let rx = w * 0.36;
                        let ry = h * 0.30;
                        let k = 0.552_284_7_f32;
                        let mut b = stroke(sw);
                        b.move_to(point(px(cx + rx), px(cy)));
                        b.cubic_bezier_to(
                            point(px(cx), px(cy + ry)),
                            point(px(cx + rx), px(cy + ry * k)),
                            point(px(cx + rx * k), px(cy + ry)),
                        );
                        b.cubic_bezier_to(
                            point(px(cx - rx), px(cy)),
                            point(px(cx - rx * k), px(cy + ry)),
                            point(px(cx - rx), px(cy + ry * k)),
                        );
                        b.cubic_bezier_to(
                            point(px(cx), px(cy - ry)),
                            point(px(cx - rx), px(cy - ry * k)),
                            point(px(cx - rx * k), px(cy - ry)),
                        );
                        b.cubic_bezier_to(
                            point(px(cx + rx), px(cy)),
                            point(px(cx + rx * k), px(cy - ry)),
                            point(px(cx + rx), px(cy - ry * k)),
                        );
                        b.close();
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Freehand) => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.18, 0.78));
                        b.line_to(pt(0.28, 0.56));
                        b.line_to(pt(0.70, 0.14));
                        b.line_to(pt(0.84, 0.28));
                        b.line_to(pt(0.42, 0.70));
                        b.close();
                        b.move_to(pt(0.60, 0.24));
                        b.line_to(pt(0.74, 0.38));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Arrow) => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.18, 0.80));
                        b.line_to(pt(0.80, 0.20));
                        b.move_to(pt(0.48, 0.20));
                        b.line_to(pt(0.80, 0.20));
                        b.line_to(pt(0.80, 0.52));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Text) => {
                        let mut b = stroke(sw * 1.08);
                        b.move_to(pt(0.20, 0.22));
                        b.line_to(pt(0.80, 0.22));
                        b.move_to(pt(0.50, 0.22));
                        b.line_to(pt(0.50, 0.82));
                        b.move_to(pt(0.36, 0.82));
                        b.line_to(pt(0.64, 0.82));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Tool(Tool::Frame) => {
                        let mut b = stroke(sw);
                        for fx in [0.30, 0.70] {
                            b.move_to(pt(fx, 0.14));
                            b.line_to(pt(fx, 0.86));
                        }
                        for fy in [0.30, 0.70] {
                            b.move_to(pt(0.14, fy));
                            b.line_to(pt(0.86, fy));
                        }
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Lock(locked) => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.20, 0.46), size(px(w * 0.60), px(h * 0.40))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw),
                            color,
                            Default::default(),
                        ));
                        let mut b = stroke(sw);
                        if locked {
                            b.move_to(pt(0.33, 0.46));
                            b.line_to(pt(0.33, 0.29));
                            b.curve_to(pt(0.67, 0.29), pt(0.50, 0.08));
                            b.line_to(pt(0.67, 0.46));
                        } else {
                            b.move_to(pt(0.33, 0.46));
                            b.line_to(pt(0.33, 0.29));
                            b.curve_to(pt(0.68, 0.25), pt(0.50, 0.08));
                        }
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Undo => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.34, 0.24));
                        b.line_to(pt(0.16, 0.42));
                        b.line_to(pt(0.34, 0.60));
                        b.move_to(pt(0.18, 0.42));
                        b.line_to(pt(0.58, 0.42));
                        b.curve_to(pt(0.80, 0.60), pt(0.82, 0.42));
                        b.curve_to(pt(0.58, 0.78), pt(0.82, 0.78));
                        b.line_to(pt(0.42, 0.78));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Redo => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.66, 0.24));
                        b.line_to(pt(0.84, 0.42));
                        b.line_to(pt(0.66, 0.60));
                        b.move_to(pt(0.82, 0.42));
                        b.line_to(pt(0.42, 0.42));
                        b.curve_to(pt(0.20, 0.60), pt(0.18, 0.42));
                        b.curve_to(pt(0.42, 0.78), pt(0.18, 0.78));
                        b.line_to(pt(0.58, 0.78));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Paste => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.20, 0.22), size(px(w * 0.60), px(h * 0.64))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw),
                            color,
                            Default::default(),
                        ));
                        window.paint_quad(quad(
                            Bounds::new(pt(0.35, 0.12), size(px(w * 0.30), px(h * 0.18))),
                            px(1.5),
                            color,
                            px(0.0),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                    Icon::Copy => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.32, 0.32), size(px(w * 0.52), px(h * 0.52))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw),
                            color,
                            Default::default(),
                        ));
                        let mut b = stroke(sw);
                        b.move_to(pt(0.66, 0.24));
                        b.line_to(pt(0.66, 0.16));
                        b.line_to(pt(0.16, 0.16));
                        b.line_to(pt(0.16, 0.66));
                        b.line_to(pt(0.24, 0.66));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Cut => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.28, 0.28));
                        b.line_to(pt(0.78, 0.78));
                        b.move_to(pt(0.78, 0.22));
                        b.line_to(pt(0.28, 0.72));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                        for cy in [0.24, 0.76] {
                            window.paint_quad(quad(
                                Bounds::new(pt(0.12, cy - 0.10), size(px(w * 0.20), px(h * 0.20))),
                                px(w * 0.10),
                                gpui::transparent_black(),
                                px(sw),
                                color,
                                Default::default(),
                            ));
                        }
                    }
                    Icon::Duplicate => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.30, 0.30), size(px(w * 0.54), px(h * 0.54))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw),
                            color,
                            Default::default(),
                        ));
                        let mut b = stroke(sw);
                        b.move_to(pt(0.57, 0.44));
                        b.line_to(pt(0.57, 0.70));
                        b.move_to(pt(0.44, 0.57));
                        b.line_to(pt(0.70, 0.57));
                        b.move_to(pt(0.66, 0.22));
                        b.line_to(pt(0.16, 0.22));
                        b.line_to(pt(0.16, 0.66));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Trash => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.16, 0.28));
                        b.line_to(pt(0.84, 0.28));
                        b.move_to(pt(0.38, 0.28));
                        b.line_to(pt(0.38, 0.16));
                        b.line_to(pt(0.62, 0.16));
                        b.line_to(pt(0.62, 0.28));
                        b.move_to(pt(0.26, 0.28));
                        b.line_to(pt(0.30, 0.84));
                        b.line_to(pt(0.70, 0.84));
                        b.line_to(pt(0.74, 0.28));
                        b.move_to(pt(0.44, 0.44));
                        b.line_to(pt(0.44, 0.70));
                        b.move_to(pt(0.56, 0.44));
                        b.line_to(pt(0.56, 0.70));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Save => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.18, 0.16));
                        b.line_to(pt(0.68, 0.16));
                        b.line_to(pt(0.84, 0.32));
                        b.line_to(pt(0.84, 0.84));
                        b.line_to(pt(0.18, 0.84));
                        b.close();
                        b.move_to(pt(0.34, 0.16));
                        b.line_to(pt(0.34, 0.38));
                        b.line_to(pt(0.62, 0.38));
                        b.line_to(pt(0.62, 0.16));
                        b.move_to(pt(0.32, 0.84));
                        b.line_to(pt(0.32, 0.58));
                        b.line_to(pt(0.70, 0.58));
                        b.line_to(pt(0.70, 0.84));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::ExportSvg => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.50, 0.16));
                        b.line_to(pt(0.50, 0.64));
                        b.move_to(pt(0.32, 0.46));
                        b.line_to(pt(0.50, 0.64));
                        b.line_to(pt(0.68, 0.46));
                        b.move_to(pt(0.18, 0.70));
                        b.line_to(pt(0.18, 0.84));
                        b.line_to(pt(0.82, 0.84));
                        b.line_to(pt(0.82, 0.70));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::ExportPdf => {
                        let mut b = stroke(sw);
                        // Folded-corner page outline
                        b.move_to(pt(0.24, 0.14));
                        b.line_to(pt(0.60, 0.14));
                        b.line_to(pt(0.78, 0.32));
                        b.line_to(pt(0.78, 0.86));
                        b.line_to(pt(0.24, 0.86));
                        b.close();
                        // Corner fold crease
                        b.move_to(pt(0.60, 0.14));
                        b.line_to(pt(0.60, 0.32));
                        b.line_to(pt(0.78, 0.32));
                        // Downward export arrow inside page
                        b.move_to(pt(0.51, 0.42));
                        b.line_to(pt(0.51, 0.72));
                        b.move_to(pt(0.39, 0.60));
                        b.line_to(pt(0.51, 0.72));
                        b.line_to(pt(0.63, 0.60));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Sun => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.30, 0.30), size(px(w * 0.40), px(h * 0.40))),
                            px(w * 0.20),
                            gpui::transparent_black(),
                            px(sw),
                            color,
                            Default::default(),
                        ));
                        let mut b = stroke(sw);
                        for i in 0..8 {
                            let a = i as f32 * std::f32::consts::FRAC_PI_4;
                            b.move_to(point(
                                px(x + w * (0.5 + a.cos() * 0.31)),
                                px(y + h * (0.5 + a.sin() * 0.31)),
                            ));
                            b.line_to(point(
                                px(x + w * (0.5 + a.cos() * 0.42)),
                                px(y + h * (0.5 + a.sin() * 0.42)),
                            ));
                        }
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Moon => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.62, 0.18));
                        b.curve_to(pt(0.24, 0.52), pt(0.24, 0.18));
                        b.curve_to(pt(0.60, 0.82), pt(0.24, 0.82));
                        b.curve_to(pt(0.80, 0.64), pt(0.74, 0.80));
                        b.curve_to(pt(0.50, 0.46), pt(0.54, 0.64));
                        b.curve_to(pt(0.62, 0.18), pt(0.46, 0.26));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Menu => {
                        let mut b = stroke(sw);
                        for fy in [0.28, 0.50, 0.72] {
                            b.move_to(pt(0.18, fy));
                            b.line_to(pt(0.82, fy));
                        }
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::LayerBack => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.50, 0.18));
                        b.line_to(pt(0.50, 0.78));
                        b.move_to(pt(0.30, 0.58));
                        b.line_to(pt(0.50, 0.78));
                        b.line_to(pt(0.70, 0.58));
                        b.move_to(pt(0.20, 0.86));
                        b.line_to(pt(0.80, 0.86));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::LayerFront => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.50, 0.82));
                        b.line_to(pt(0.50, 0.22));
                        b.move_to(pt(0.30, 0.42));
                        b.line_to(pt(0.50, 0.22));
                        b.line_to(pt(0.70, 0.42));
                        b.move_to(pt(0.20, 0.14));
                        b.line_to(pt(0.80, 0.14));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::StrokeThin => {
                        let mut b = stroke(1.4);
                        b.move_to(pt(0.14, 0.50));
                        b.line_to(pt(0.86, 0.50));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::StrokeBold => {
                        let mut b = stroke(2.6);
                        b.move_to(pt(0.14, 0.50));
                        b.line_to(pt(0.86, 0.50));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::StrokeHeavy => {
                        let mut b = stroke(4.0);
                        b.move_to(pt(0.14, 0.50));
                        b.line_to(pt(0.86, 0.50));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::SloppyClean => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.14, 0.50));
                        b.line_to(pt(0.86, 0.50));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::SloppySketch => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.12, 0.52));
                        b.curve_to(pt(0.40, 0.50), pt(0.26, 0.24));
                        b.curve_to(pt(0.66, 0.50), pt(0.53, 0.76));
                        b.curve_to(pt(0.88, 0.48), pt(0.77, 0.24));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::LinePlain => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.16, 0.50));
                        b.line_to(pt(0.84, 0.50));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::LineArrow => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.14, 0.50));
                        b.line_to(pt(0.84, 0.50));
                        b.move_to(pt(0.60, 0.28));
                        b.line_to(pt(0.84, 0.50));
                        b.line_to(pt(0.60, 0.72));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::BgNone => {
                        let mut b = stroke(sw * 0.9);
                        b.move_to(pt(0.22, 0.78));
                        b.line_to(pt(0.78, 0.22));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::BgFill => {
                        let mut b = stroke(sw * 0.85);
                        b.move_to(pt(0.18, 0.48));
                        b.line_to(pt(0.48, 0.18));
                        b.move_to(pt(0.18, 0.82));
                        b.line_to(pt(0.82, 0.18));
                        b.move_to(pt(0.52, 0.82));
                        b.line_to(pt(0.82, 0.52));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::BgCross => {
                        let mut b = stroke(sw * 0.78);
                        b.move_to(pt(0.20, 0.80));
                        b.line_to(pt(0.80, 0.20));
                        b.move_to(pt(0.20, 0.20));
                        b.line_to(pt(0.80, 0.80));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::BgSolid => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.20, 0.20), size(px(w * 0.60), px(h * 0.60))),
                            px(3.0),
                            color,
                            px(0.0),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                    Icon::StrokeDash => {
                        let mut b = stroke(1.8);
                        b.move_to(pt(0.12, 0.50));
                        b.line_to(pt(0.32, 0.50));
                        b.move_to(pt(0.42, 0.50));
                        b.line_to(pt(0.62, 0.50));
                        b.move_to(pt(0.72, 0.50));
                        b.line_to(pt(0.90, 0.50));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::StrokeDot => {
                        for fx in [0.20, 0.40, 0.60, 0.80] {
                            window.paint_quad(quad(
                                Bounds::new(pt(fx - 0.06, 0.44), size(px(w * 0.12), px(h * 0.12))),
                                px(w * 0.06),
                                color,
                                px(0.0),
                                gpui::transparent_black(),
                                Default::default(),
                            ));
                        }
                    }
                    Icon::EdgeSharp => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.20, 0.80));
                        b.line_to(pt(0.20, 0.24));
                        b.line_to(pt(0.80, 0.24));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::EdgeRound => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.20, 0.80));
                        b.line_to(pt(0.20, 0.50));
                        b.curve_to(pt(0.50, 0.24), pt(0.20, 0.24));
                        b.line_to(pt(0.80, 0.24));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Grid => {
                        for fx in [0.26, 0.50, 0.74] {
                            for fy in [0.26, 0.50, 0.74] {
                                window.paint_quad(quad(
                                    Bounds::new(pt(fx - 0.05, fy - 0.05), size(px(w * 0.10), px(h * 0.10))),
                                    px(w * 0.05),
                                    color,
                                    px(0.0),
                                    gpui::transparent_black(),
                                    Default::default(),
                                ));
                            }
                        }
                    }
                    Icon::Group => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.16, 0.16), size(px(w * 0.42), px(h * 0.42))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw * 0.85),
                            color,
                            Default::default(),
                        ));
                        window.paint_quad(quad(
                            Bounds::new(pt(0.42, 0.42), size(px(w * 0.42), px(h * 0.42))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw * 0.85),
                            color,
                            Default::default(),
                        ));
                    }
                    Icon::Ungroup => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.14, 0.14), size(px(w * 0.34), px(h * 0.34))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw * 0.85),
                            color,
                            Default::default(),
                        ));
                        window.paint_quad(quad(
                            Bounds::new(pt(0.52, 0.52), size(px(w * 0.34), px(h * 0.34))),
                            px(2.0),
                            gpui::transparent_black(),
                            px(sw * 0.85),
                            color,
                            Default::default(),
                        ));
                    }
                    Icon::Help => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.32, 0.32));
                        b.curve_to(pt(0.50, 0.16), pt(0.32, 0.16));
                        b.curve_to(pt(0.68, 0.34), pt(0.68, 0.16));
                        b.curve_to(pt(0.50, 0.56), pt(0.68, 0.48));
                        b.line_to(pt(0.50, 0.64));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                        window.paint_quad(quad(
                            Bounds::new(pt(0.44, 0.74), size(px(w * 0.12), px(h * 0.12))),
                            px(w * 0.06),
                            color,
                            px(0.0),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                    Icon::Minus => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.22, 0.50));
                        b.line_to(pt(0.78, 0.50));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Plus => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.22, 0.50));
                        b.line_to(pt(0.78, 0.50));
                        b.move_to(pt(0.50, 0.22));
                        b.line_to(pt(0.50, 0.78));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Play => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.28, 0.18));
                        b.line_to(pt(0.80, 0.50));
                        b.line_to(pt(0.28, 0.82));
                        b.close();
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::ChevronLeft => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.64, 0.20));
                        b.line_to(pt(0.34, 0.50));
                        b.line_to(pt(0.64, 0.80));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::ChevronRight => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.36, 0.20));
                        b.line_to(pt(0.66, 0.50));
                        b.line_to(pt(0.36, 0.80));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Icon::Close => {
                        let mut b = stroke(sw);
                        b.move_to(pt(0.24, 0.24));
                        b.line_to(pt(0.76, 0.76));
                        b.move_to(pt(0.76, 0.24));
                        b.line_to(pt(0.24, 0.76));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                }
            },
        )
        .size_full(),
    )
}
