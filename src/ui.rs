use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder as _, px, rgb,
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
                        .child("Pick a tool (V, R, E, P, A, T) and click or drag to draw"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child("Scroll or Space+drag to pan · Ctrl+scroll to zoom · Ctrl+S save · Ctrl+E SVG"),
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
    let panel = floating_pill(theme)
        .p_1()
        .flex()
        .items_center()
        .gap_1()
        .children(Tool::ALL.into_iter().map(|tool| {
            let is_active = tool == active_tool;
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
                .text_color(if is_active { theme.accent } else { theme.text })
                .when(!is_active, |el| el.hover(|s| s.bg(theme.surface_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_tool(tool, cx);
                }))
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
        .gap_1()
        .child(action_btn("btn-undo", "Undo", can_undo, theme, cx, |this, cx| {
            this.undo(cx);
        }))
        .child(action_btn("btn-redo", "Redo", can_redo, theme, cx, |this, cx| {
            this.redo(cx);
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
        .child(
            div()
                .id("toggle-fill")
                .px_2()
                .py_0p5()
                .rounded(px(6.0))
                .cursor_pointer()
                .text_xs()
                .bg(if filled {
                    theme.surface_active
                } else {
                    gpui::transparent_black()
                })
                .text_color(if filled {
                    theme.accent
                } else {
                    theme.text_muted
                })
                .when(!filled, |el| el.hover(|s| s.bg(theme.surface_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_fill(cx);
                }))
                .child(if filled { "Fill: On" } else { "Fill: Off" }),
        )
        .when(show_arrow_toggle, |d| {
            d.child(separator(theme)).child(
                div()
                    .id("toggle-arrowhead")
                    .px_2()
                    .py_0p5()
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .text_xs()
                    .bg(if arrowhead {
                        theme.surface_active
                    } else {
                        gpui::transparent_black()
                    })
                    .text_color(if arrowhead {
                        theme.accent
                    } else {
                        theme.text_muted
                    })
                    .when(!arrowhead, |el| el.hover(|s| s.bg(theme.surface_hover)))
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_arrowhead(cx);
                    }))
                    .child(if arrowhead { "Head: On" } else { "Line" }),
            )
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
        .gap_1()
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
    let bg: gpui::Hsla = if toast.is_error {
        rgb(0x7f1d1d).alpha(0.95).into()
    } else {
        theme.panel_bg
    };
    let border = if toast.is_error {
        rgb(0xef4444).into()
    } else {
        theme.panel_border
    };
    let text_color = if toast.is_error {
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
                .rounded(px(8.0))
                .bg(bg)
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(text_color)
                .child(toast.message.clone()),
        )
}

fn floating_pill(theme: &CanvasTheme) -> gpui::Div {
    div()
        .rounded(px(10.0))
        .bg(theme.panel_bg)
        .border_1()
        .border_color(theme.panel_border)
}

fn separator(theme: &CanvasTheme) -> gpui::Div {
    div().w(px(1.0)).h(px(18.0)).mx_0p5().bg(theme.panel_border)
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
        .when(!enabled, |el| el.opacity(0.45))
        .child(label)
}
