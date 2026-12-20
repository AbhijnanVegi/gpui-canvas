use gpui::{
    Bounds, Context, FontWeight, Hsla, InteractiveElement, IntoElement, LineCap, LineJoin,
    ParentElement, PathBuilder, PathStyle, StatefulInteractiveElement, StrokeOptions, Styled,
    canvas, div, point, prelude::FluentBuilder as _, px, quad, rgb, size,
};

use crate::app::{CanvasApp, Toast, file_name};
use crate::render::CanvasTheme;
use crate::scene::{PALETTE, STROKE_WIDTHS, Tool, parse_hex_rgb};

pub fn render_empty_hint(theme: &CanvasTheme) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_muted)
                        .child("gpui-canvas"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child("Draw shapes, double-click for text, drag on canvas to select"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child("Ctrl+C/V/D copy·paste·dup · Space+drag pan · Ctrl+scroll zoom · Q lock tool"),
                ),
        )
}

pub fn render_file_badge(app: &CanvasApp, theme: &CanvasTheme) -> impl IntoElement {
    let name = file_name(&app.file_path);
    let dirty = app.dirty;
    floating_pill(theme)
        .absolute()
        .top(px(14.0))
        .left(px(14.0))
        .px_3()
        .py_1p5()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child("gpui-canvas"),
        )
        .child(div().text_xs().text_color(theme.text_muted).child("/"))
        .child(
            div()
                .text_xs()
                .text_color(theme.text_muted)
                .child(if dirty { format!("{name} •") } else { name }),
        )
}

pub fn render_toolbar(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let active_tool = app.tool;
    let locked = app.tool_locked;
    let panel = floating_pill(theme)
        .p_1()
        .flex()
        .items_center()
        .gap_0p5()
        .child(
            div()
                .id("tool-lock")
                .px_2()
                .py_1p5()
                .rounded(px(8.0))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_1()
                .bg(if locked {
                    theme.surface_active
                } else {
                    gpui::transparent_black()
                })
                .when(!locked, |el| el.hover(|s| s.bg(theme.surface_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_tool_lock(cx);
                }))
                .child(lock_icon(
                    locked,
                    if locked { theme.accent } else { theme.text_muted },
                )),
        )
        .child(separator(theme))
        .children(Tool::ALL.into_iter().map(|tool| {
            let is_active = tool == active_tool;
            let icon_color = if is_active { theme.accent } else { theme.text };
            div()
                .id(("tool", tool as usize))
                .px_2p5()
                .py_1p5()
                .rounded(px(8.0))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_1p5()
                .bg(if is_active {
                    theme.surface_active
                } else {
                    gpui::transparent_black()
                })
                .text_color(icon_color)
                .when(!is_active, |el| el.hover(|s| s.bg(theme.surface_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_tool(tool, cx);
                }))
                .child(tool_icon(tool, icon_color))
                .child(
                    div()
                        .text_xs()
                        .font_weight(if is_active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .child(tool.label()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(if is_active {
                            theme.accent
                        } else {
                            theme.text_muted
                        })
                        .opacity(0.8)
                        .child(tool.shortcut()),
                )
        }));

    div()
        .absolute()
        .top(px(14.0))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(panel)
}

pub fn render_selection_bar(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let count = app.selected_ids.len();
    let label = if count == 1 {
        "1 selected".to_string()
    } else {
        format!("{count} selected")
    };

    let bar = floating_pill(theme)
        .px_1p5()
        .py_1()
        .flex()
        .items_center()
        .gap_0p5()
        .child(
            div()
                .px_2()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_muted)
                .child(label),
        )
        .child(separator(theme))
        .child(action_btn("sel-copy", "Copy", true, theme, cx, |this, cx| {
            this.copy_selected(cx);
        }))
        .child(action_btn("sel-cut", "Cut", true, theme, cx, |this, cx| {
            this.cut_selected(cx);
        }))
        .child(action_btn("sel-dup", "Dup", true, theme, cx, |this, cx| {
            this.duplicate_selected(cx);
        }))
        .child(separator(theme))
        .child(action_btn("sel-front", "Front", true, theme, cx, |this, cx| {
            this.bring_selected_to_front(cx);
        }))
        .child(action_btn("sel-back", "Back", true, theme, cx, |this, cx| {
            this.send_selected_to_back(cx);
        }))
        .child(separator(theme))
        .child(
            div()
                .id("sel-del")
                .px_2()
                .py_1()
                .rounded(px(6.0))
                .cursor_pointer()
                .text_xs()
                .text_color(rgb(0xf87171))
                .hover(|s| s.bg(rgb(0xef4444).alpha(0.14)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.delete_selected(cx);
                }))
                .child("Delete"),
        );

    div()
        .absolute()
        .top(px(62.0))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(bar)
}

pub fn render_actions(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let can_undo = app.history.can_undo();
    let can_redo = app.history.can_redo();
    let theme_label = if app.dark_mode { "Light" } else { "Dark" };

    floating_pill(theme)
        .absolute()
        .top(px(14.0))
        .right(px(14.0))
        .p_1()
        .flex()
        .items_center()
        .gap_0p5()
        .child(action_btn("btn-undo", "Undo", can_undo, theme, cx, |this, cx| {
            this.undo(cx);
        }))
        .child(action_btn("btn-redo", "Redo", can_redo, theme, cx, |this, cx| {
            this.redo(cx);
        }))
        .child(separator(theme))
        .child(action_btn("btn-paste", "Paste", true, theme, cx, |this, cx| {
            this.paste_from_clipboard(cx);
        }))
        .child(separator(theme))
        .child(action_btn("btn-save", "Save", true, theme, cx, |this, cx| {
            this.save_to_disk(cx);
        }))
        .child(action_btn("btn-load", "Load", true, theme, cx, |this, cx| {
            this.load_from_disk(cx);
        }))
        .child(action_btn("btn-svg", "SVG", true, theme, cx, |this, cx| {
            this.export_svg(cx);
        }))
        .child(separator(theme))
        .child(action_btn("btn-theme", theme_label, true, theme, cx, |this, cx| {
            this.toggle_theme(cx);
        }))
}

pub fn render_style_bar(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let active_rgb = parse_hex_rgb(&app.style.stroke_color);
    let active_width = app.style.stroke_width;
    let filled = app.style.filled;
    let rough = app.style.rough;
    let show_arrow_toggle = app.tool == Tool::Arrow || app.selected_is_arrow();
    let arrowhead = app.active_arrowhead();

    floating_pill(theme)
        .absolute()
        .bottom(px(14.0))
        .left(px(14.0))
        .px_2p5()
        .py_1p5()
        .flex()
        .items_center()
        .gap_2()
        // Color swatches
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .children(PALETTE.into_iter().enumerate().map(|(idx, swatch)| {
                    let selected = active_rgb == swatch.rgb;
                    div()
                        .id(("swatch", idx))
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(rgb(swatch.rgb))
                        .border_2()
                        .border_color(if selected {
                            theme.accent
                        } else {
                            theme.panel_border
                        })
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_stroke_color(swatch.rgb, cx);
                        }))
                })),
        )
        .child(separator(theme))
        // Stroke widths
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .children(STROKE_WIDTHS.into_iter().enumerate().map(|(idx, (w, label))| {
                    let selected = (active_width - w).abs() < 0.25;
                    div()
                        .id(("width", idx))
                        .px_2()
                        .py_0p5()
                        .rounded(px(6.0))
                        .cursor_pointer()
                        .text_xs()
                        .bg(if selected {
                            theme.surface_active
                        } else {
                            gpui::transparent_black()
                        })
                        .text_color(if selected {
                            theme.accent
                        } else {
                            theme.text_muted
                        })
                        .when(!selected, |el| el.hover(|s| s.bg(theme.surface_hover)))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_stroke_width(w, cx);
                        }))
                        .child(label)
                })),
        )
        .child(separator(theme))
        // Fill toggle
        .child(style_toggle(
            "toggle-fill",
            if filled { "Fill: On" } else { "Fill: Off" },
            filled,
            theme,
            cx,
            |this, cx| this.toggle_fill(cx),
        ))
        // Hand-drawn / Sketch toggle
        .child(style_toggle(
            "toggle-rough",
            if rough { "Sketch" } else { "Clean" },
            rough,
            theme,
            cx,
            |this, cx| this.toggle_rough(cx),
        ))
        .when(show_arrow_toggle, |d| {
            d.child(separator(theme)).child(style_toggle(
                "toggle-arrowhead",
                if arrowhead { "Head: On" } else { "Line" },
                arrowhead,
                theme,
                cx,
                |this, cx| this.toggle_arrowhead(cx),
            ))
        })
}

pub fn render_zoom_bar(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let pct = (app.scene.viewport.zoom * 100.0).round() as i32;
    let count = app.scene.elements.len();

    floating_pill(theme)
        .absolute()
        .bottom(px(14.0))
        .right(px(14.0))
        .p_1()
        .flex()
        .items_center()
        .gap_0p5()
        .child(
            div()
                .px_2()
                .text_xs()
                .text_color(theme.text_muted)
                .child(if count == 1 {
                    "1 item".to_string()
                } else {
                    format!("{count} items")
                }),
        )
        .child(separator(theme))
        .child(action_btn("btn-zoom-out", "−", true, theme, cx, |this, cx| {
            this.zoom_by(1.0 / 1.2, None, cx);
        }))
        .child(
            div()
                .id("btn-zoom-reset")
                .px_2()
                .py_1()
                .rounded(px(6.0))
                .cursor_pointer()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .hover(|s| s.bg(theme.surface_hover))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.reset_view(cx);
                }))
                .child(format!("{pct}%")),
        )
        .child(action_btn("btn-zoom-in", "+", true, theme, cx, |this, cx| {
            this.zoom_by(1.2, None, cx);
        }))
}

pub fn render_toast(toast: &Toast, theme: &CanvasTheme) -> impl IntoElement {
    let bg: Hsla = if toast.is_error {
        rgb(0x7f1d1d).alpha(0.95).into()
    } else {
        theme.panel_bg
    };
    let border: Hsla = if toast.is_error {
        rgb(0xef4444).into()
    } else {
        theme.panel_border
    };
    let text_color: Hsla = if toast.is_error {
        rgb(0xfecaca).into()
    } else {
        theme.text
    };

    div()
        .absolute()
        .bottom(px(62.0))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            div()
                .px_3p5()
                .py_1p5()
                .rounded(px(10.0))
                .bg(bg)
                .border_1()
                .border_color(border)
                .shadow_sm()
                .text_xs()
                .text_color(text_color)
                .child(toast.message.clone()),
        )
}

fn floating_pill(theme: &CanvasTheme) -> gpui::Div {
    div()
        .rounded(px(12.0))
        .bg(theme.panel_bg)
        .border_1()
        .border_color(theme.panel_border)
        .shadow_md()
}

fn separator(theme: &CanvasTheme) -> gpui::Div {
    div().w(px(1.0)).h(px(18.0)).mx_0p5().bg(theme.panel_border)
}

fn style_toggle(
    id: &'static str,
    label: &'static str,
    active: bool,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
    handler: impl Fn(&mut CanvasApp, &mut Context<CanvasApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded(px(6.0))
        .cursor_pointer()
        .text_xs()
        .bg(if active {
            theme.surface_active
        } else {
            gpui::transparent_black()
        })
        .text_color(if active {
            theme.accent
        } else {
            theme.text_muted
        })
        .when(!active, |el| el.hover(|s| s.bg(theme.surface_hover)))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            handler(this, cx);
        }))
        .child(label)
}

fn action_btn(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
    handler: impl Fn(&mut CanvasApp, &mut Context<CanvasApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(px(6.0))
        .text_xs()
        .text_color(if enabled {
            theme.text
        } else {
            theme.text_muted
        })
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(|s| s.bg(theme.surface_hover))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    handler(this, cx);
                }))
        })
        .when(!enabled, |el| el.opacity(0.42))
        .child(label)
}

fn icon_stroke(width: f32) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }))
}

fn tool_icon(tool: Tool, color: Hsla) -> impl IntoElement {
    div().w(px(14.0)).h(px(14.0)).child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let x = f32::from(bounds.left());
                let y = f32::from(bounds.top());
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                let pt = |fx: f32, fy: f32| point(px(x + w * fx), px(y + h * fy));

                match tool {
                    Tool::Select => {
                        let mut b = icon_stroke(1.4);
                        b.move_to(pt(0.22, 0.14));
                        b.line_to(pt(0.22, 0.82));
                        b.line_to(pt(0.42, 0.64));
                        b.line_to(pt(0.62, 0.86));
                        b.line_to(pt(0.72, 0.78));
                        b.line_to(pt(0.54, 0.56));
                        b.line_to(pt(0.80, 0.52));
                        b.close();
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Tool::Rect => {
                        window.paint_quad(quad(
                            Bounds::new(pt(0.14, 0.20), size(px(w * 0.72), px(h * 0.60))),
                            px(2.5),
                            gpui::transparent_black(),
                            px(1.5),
                            color,
                            Default::default(),
                        ));
                    }
                    Tool::Ellipse => {
                        let cx = x + w * 0.5;
                        let cy = y + h * 0.5;
                        let rx = w * 0.36;
                        let ry = h * 0.30;
                        let k = 0.552_284_7_f32;
                        let mut b = icon_stroke(1.5);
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
                    Tool::Freehand => {
                        let mut b = icon_stroke(1.5);
                        b.move_to(pt(0.16, 0.72));
                        b.curve_to(pt(0.50, 0.44), pt(0.28, 0.16));
                        b.curve_to(pt(0.84, 0.30), pt(0.70, 0.80));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Tool::Arrow => {
                        let mut b = icon_stroke(1.5);
                        b.move_to(pt(0.16, 0.80));
                        b.line_to(pt(0.82, 0.20));
                        b.move_to(pt(0.50, 0.20));
                        b.line_to(pt(0.82, 0.20));
                        b.line_to(pt(0.82, 0.52));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, color);
                        }
                    }
                    Tool::Text => {
                        let mut b = icon_stroke(1.6);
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
                }
            },
        )
        .size_full(),
    )
}

fn lock_icon(locked: bool, color: Hsla) -> impl IntoElement {
    div().w(px(14.0)).h(px(14.0)).child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let x = f32::from(bounds.left());
                let y = f32::from(bounds.top());
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                let pt = |fx: f32, fy: f32| point(px(x + w * fx), px(y + h * fy));

                window.paint_quad(quad(
                    Bounds::new(pt(0.20, 0.46), size(px(w * 0.60), px(h * 0.42))),
                    px(2.0),
                    gpui::transparent_black(),
                    px(1.4),
                    color,
                    Default::default(),
                ));
                let mut b = icon_stroke(1.4);
                if locked {
                    b.move_to(pt(0.32, 0.46));
                    b.line_to(pt(0.32, 0.28));
                    b.curve_to(pt(0.68, 0.28), pt(0.50, 0.08));
                    b.line_to(pt(0.68, 0.46));
                } else {
                    b.move_to(pt(0.32, 0.46));
                    b.line_to(pt(0.32, 0.28));
                    b.curve_to(pt(0.68, 0.26), pt(0.50, 0.08));
                }
                if let Ok(p) = b.build() {
                    window.paint_path(p, color);
                }
            },
        )
        .size_full(),
    )
}
