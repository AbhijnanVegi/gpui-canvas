use std::cell::RefCell;

use gpui::{
    Bounds, Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels,
    Point, StatefulInteractiveElement, Styled, canvas, div, prelude::FluentBuilder as _, px,
};

thread_local! {
    static CHROME_BOUNDS: RefCell<Vec<Bounds<Pixels>>> = const { RefCell::new(Vec::new()) };
}

pub fn reset_chrome_bounds() {
    CHROME_BOUNDS.with(|b| b.borrow_mut().clear());
}

pub fn point_in_chrome(p: Point<Pixels>) -> bool {
    CHROME_BOUNDS.with(|b| b.borrow().iter().any(|r| r.contains(&p)))
}

fn chrome_tracker() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, _, _, _| {
            CHROME_BOUNDS.with(|b| b.borrow_mut().push(bounds));
        },
    )
    .absolute()
    .inset_0()
}

use crate::app::{CanvasApp, Toast, file_name};
use crate::icons::{Icon, icon};
use crate::render::{CanvasTheme, swatch_hsla};
use crate::scene::{
    AlignOp, FONT_SIZES, FillStyle, FontFamily, OPACITY_PRESETS, PALETTE, STROKE_WIDTHS,
    StrokeStyle, Tool, parse_hex_rgb,
};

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
                .items_center()
                .gap_2p5()
                .child(
                    div()
                        .w(px(34.0))
                        .h(px(34.0))
                        .rounded(px(9.0))
                        .bg(theme.surface_active)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(Icon::Tool(Tool::Freehand), 18.0, theme.accent)),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_family("Excalifont")
                        .text_color(theme.text)
                        .opacity(0.88)
                        .child("gpui-canvas"),
                ),
        )
}

pub fn render_file_badge(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let name = file_name(&app.file_path);
    let dirty = app.dirty;
    let open = app.menu_open;
    let narrow = app.is_narrow_phone();
    let pad = if app.is_compact_viewport() {
        12.0
    } else {
        16.0
    };
    floating_card(theme)
        .id("file-menu-btn")
        .absolute()
        .top(px(pad))
        .left(px(pad))
        .h(px(38.0))
        .px_2p5()
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_2()
        .when(open, |el| {
            el.bg(theme.surface_active).border_color(theme.selection)
        })
        .when(!open, |el| el.hover(|s| s.bg(theme.surface_hover)))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(cx.listener(|this, _, _, cx| {
            this.toggle_menu(cx);
        }))
        .child(icon(
            Icon::Menu,
            15.0,
            if open { theme.accent } else { theme.text_muted },
        ))
        .when(!narrow, |d| {
            d.child(
                div()
                    .max_w(px(160.0))
                    .truncate()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if open { theme.accent } else { theme.text })
                    .child(name),
            )
        })
        .when(dirty, |d| {
            d.child(
                div()
                    .w(px(6.0))
                    .h(px(6.0))
                    .rounded_full()
                    .bg(theme.selection),
            )
        })
        .when(!dirty && app.auto_reload, |d| {
            d.child(
                div()
                    .w(px(6.0))
                    .h(px(6.0))
                    .rounded_full()
                    .bg(gpui::rgb(0x2f9e44)),
            )
        })
}

pub fn render_menu_popover(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let current_path = app.file_path.clone();
    let recent = app.recent_diagrams.clone();

    let mut rows = Vec::with_capacity(recent.len());
    for (idx, item) in recent.into_iter().enumerate() {
        let is_current = item.path == current_path;
        let open_path = item.path.clone();
        let del_path = item.path.clone();
        let count_label = if item.element_count == 1 {
            "1 obj".to_string()
        } else {
            format!("{} obj", item.element_count)
        };

        rows.push(
            div()
                .id(("recent-item", idx))
                .px_2()
                .py_1p5()
                .rounded(px(7.0))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .bg(if is_current {
                    theme.surface_active
                } else {
                    gpui::transparent_black()
                })
                .when(!is_current, |el| el.hover(|s| s.bg(theme.surface_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_diagram(open_path.clone(), cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(if is_current {
                                    theme.selection
                                } else {
                                    theme.panel_border
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(if is_current {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if is_current {
                                    theme.accent
                                } else {
                                    theme.text
                                })
                                .child(item.name),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .flex_shrink_0()
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_muted)
                                .child(count_label),
                        )
                        .when(!is_current, |d| {
                            d.child(
                                div()
                                    .id(("recent-del", idx))
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded(px(5.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|s| s.bg(theme.danger_bg))
                                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.delete_saved_diagram(del_path.clone(), cx);
                                    }))
                                    .child(icon(Icon::Trash, 12.0, theme.text_muted)),
                            )
                        }),
                ),
        );
    }

    let compact = app.is_compact_viewport();
    let sc = |s: &'static str| if compact { "" } else { s };
    let max_menu_h = (app.last_viewport_size.y - 84.0).max(200.0);
    floating_card(theme)
        .id("menu-popover")
        .absolute()
        .top(px(if compact { 58.0 } else { 62.0 }))
        .left(px(if compact { 12.0 } else { 16.0 }))
        .w(px(if compact { 232.0 } else { 252.0 }))
        .max_h(px(max_menu_h))
        .overflow_y_scroll()
        .p_2()
        .flex()
        .flex_col()
        .gap_1()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .child(menu_action_row(
            "menu-new",
            Icon::Plus,
            "New diagram",
            "",
            theme,
            false,
            cx,
            |t, cx| t.new_diagram(cx),
        ))
        .child(menu_action_row(
            "menu-save",
            Icon::Save,
            "Save",
            sc("Ctrl+S"),
            theme,
            false,
            cx,
            |t, cx| t.save_to_disk(cx),
        ))
        .when(cfg!(target_family = "wasm"), |d| {
            d.child(menu_action_row(
                "menu-open-file",
                Icon::ExportSvg,
                "Import .gcanvas",
                sc("Ctrl+O"),
                theme,
                false,
                cx,
                |t, cx| {
                    #[cfg(target_family = "wasm")]
                    t.open_file_picker(cx);
                    #[cfg(not(target_family = "wasm"))]
                    let _ = (t, cx);
                },
            ))
            .child(menu_action_row(
                "menu-download-file",
                Icon::Save,
                "Download .gcanvas",
                "",
                theme,
                false,
                cx,
                |t, cx| {
                    #[cfg(target_family = "wasm")]
                    t.download_diagram(cx);
                    #[cfg(not(target_family = "wasm"))]
                    let _ = (t, cx);
                },
            ))
        })
        .child(menu_action_row(
            "menu-present",
            Icon::Play,
            "Present slides",
            sc("Ctrl+Shift+P"),
            theme,
            false,
            cx,
            |t, cx| t.start_presentation(cx),
        ))
        .child(menu_action_row(
            "menu-copy-svg",
            Icon::Copy,
            "Copy as SVG",
            sc("Ctrl+Shift+C"),
            theme,
            false,
            cx,
            |t, cx| t.copy_as_svg(cx),
        ))
        .child(menu_action_row(
            "menu-grid",
            Icon::Grid,
            if app.show_grid {
                "Hide dot grid"
            } else {
                "Show dot grid"
            },
            sc("Ctrl+'"),
            theme,
            false,
            cx,
            |t, cx| t.toggle_grid(cx),
        ))
        .when(cfg!(not(target_family = "wasm")), |d| {
            d.child(menu_action_row(
                "menu-reload",
                Icon::Redo,
                if app.auto_reload {
                    "Live reload: On"
                } else {
                    "Live reload: Off"
                },
                "",
                theme,
                false,
                cx,
                |t, cx| t.toggle_auto_reload(cx),
            ))
        })
        .child(menu_action_row(
            "menu-svg",
            Icon::ExportSvg,
            "Export SVG",
            sc("Ctrl+E"),
            theme,
            false,
            cx,
            |t, cx| t.export_svg(cx),
        ))
        .child(menu_action_row(
            "menu-pdf",
            Icon::ExportPdf,
            "Export PDF",
            sc("Ctrl+Shift+E"),
            theme,
            false,
            cx,
            |t, cx| t.export_pdf(cx),
        ))
        .child(menu_action_row(
            "menu-clear",
            Icon::Trash,
            "Clear canvas",
            "",
            theme,
            true,
            cx,
            |t, cx| t.clear_canvas(cx),
        ))
        .child(div().my_1().h(px(1.0)).w_full().bg(theme.panel_border))
        .child(
            div()
                .px_2()
                .pb_0p5()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_muted)
                .child("Previous diagrams"),
        )
        .when(rows.is_empty(), |d| {
            d.child(
                div()
                    .px_2()
                    .py_2()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .opacity(0.8)
                    .child("No saved diagrams yet. Press Ctrl+S to save."),
            )
        })
        .when(!rows.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .max_h(px(280.0))
                    .overflow_y_hidden()
                    .children(rows),
            )
        })
}

fn menu_action_row(
    id: &'static str,
    ic: Icon,
    label: &'static str,
    shortcut: &'static str,
    theme: &CanvasTheme,
    danger: bool,
    cx: &mut Context<CanvasApp>,
    handler: impl Fn(&mut CanvasApp, &mut Context<CanvasApp>) + 'static,
) -> impl IntoElement {
    let fg = if danger { theme.danger } else { theme.text };
    div()
        .id(id)
        .px_2()
        .py_1p5()
        .rounded(px(7.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .hover(|s| {
            s.bg(if danger {
                theme.danger_bg
            } else {
                theme.surface_hover
            })
        })
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            handler(this, cx);
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(ic, 14.0, fg))
                .child(div().text_xs().text_color(fg).child(label)),
        )
        .when(!shortcut.is_empty(), |d| {
            d.child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted)
                    .child(shortcut),
            )
        })
}

/// Excalidraw/tldraw-style compact icon-only floating toolbar centered at the top.
pub fn render_toolbar(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let active_tool = app.tool;
    let locked = app.tool_locked;
    let compact = app.is_compact_viewport();
    let btn_sz = if compact { 29.0 } else { 36.0 };

    let panel = floating_card(theme)
        .id("toolbar-scroll")
        .when(compact, |el| el.max_w_full().overflow_x_scroll())
        .p(px(if compact { 3.0 } else { 4.0 }))
        .flex()
        .items_center()
        .gap(px(if compact { 1.5 } else { 2.0 }))
        .child(
            div()
                .id("tool-lock")
                .flex_shrink_0()
                .w(px(if compact { 28.0 } else { 34.0 }))
                .h(px(if compact { 30.0 } else { 34.0 }))
                .rounded(px(8.0))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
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
                .child(icon(
                    Icon::Lock(locked),
                    15.0,
                    if locked { theme.accent } else { theme.text_muted },
                )),
        )
        .child(v_sep(theme))
        .children(Tool::ALL.into_iter().enumerate().map(|(idx, tool)| {
            let is_active = tool == active_tool;
            let fg = if is_active { theme.accent } else { theme.text };
            div()
                .id(("tool", idx))
                .relative()
                .flex_shrink_0()
                .w(px(btn_sz))
                .h(px(btn_sz))
                .rounded(px(8.0))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .bg(if is_active {
                    theme.surface_active
                } else {
                    gpui::transparent_black()
                })
                .when(!is_active, |el| el.hover(|s| s.bg(theme.surface_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_tool(tool, cx);
                }))
                .child(icon(Icon::Tool(tool), if compact { 16.0 } else { 17.0 }, fg))
                .when(!compact, |d| {
                    d.child(
                        div()
                            .absolute()
                            .right(px(4.0))
                            .bottom(px(2.0))
                            .text_size(px(9.0))
                            .text_color(if is_active {
                                theme.accent
                            } else {
                                theme.text_muted
                            })
                            .opacity(0.75)
                            .child(format!("{}", tool.badge())),
                    )
                })
        }));

    div()
        .absolute()
        .when(compact, |d| d.bottom(px(12.0)).left(px(10.0)).right(px(10.0)))
        .when(!compact, |d| d.top(px(16.0)).left_0().right_0())
        .flex()
        .justify_center()
        .child(panel)
}

/// Compact top-right utility pill (Present, Paste & Theme toggle; file actions live in the menu).
pub fn render_actions(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let theme_icon = if app.dark_mode { Icon::Sun } else { Icon::Moon };
    let slides = app.slide_count();
    let compact = app.is_compact_viewport();
    let pad = if compact { 12.0 } else { 16.0 };
    floating_card(theme)
        .absolute()
        .top(px(pad))
        .right(px(pad))
        .p(px(4.0))
        .flex()
        .items_center()
        .gap(px(2.0))
        .child(
            div()
                .id("btn-present")
                .h(px(30.0))
                .px_2()
                .rounded(px(7.0))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_1p5()
                .bg(if slides > 0 {
                    theme.surface_active
                } else {
                    gpui::transparent_black()
                })
                .when(slides == 0, |el| el.hover(|s| s.bg(theme.surface_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.start_presentation(cx);
                }))
                .child(icon(
                    Icon::Play,
                    13.0,
                    if slides > 0 {
                        theme.accent
                    } else {
                        theme.text_muted
                    },
                ))
                .when(slides > 0, |d| {
                    d.child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.accent)
                            .child(format!("{slides}")),
                    )
                }),
        )
        .when(!compact, |d| {
            d.child(v_sep(theme)).child(icon_btn(
                "btn-paste",
                Icon::Paste,
                true,
                theme,
                cx,
                |t, cx| {
                    t.paste_from_clipboard(cx);
                },
            ))
        })
        .child(v_sep(theme))
        .child(icon_btn("btn-theme", theme_icon, true, theme, cx, |t, cx| {
            t.toggle_theme(cx);
        }))
}

/// Minimal floating bottom-center HUD shown during Presentation Mode.
pub fn render_presentation_hud(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let Some(pres) = &app.presentation else {
        return div().into_any_element();
    };
    let total = pres.slides.len();
    let idx = pres.index;
    let can_prev = idx > 0;
    let can_next = idx + 1 < total;
    let title = pres
        .slides
        .get(idx)
        .map(|(_, _, t)| t.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("Slide {}", idx + 1));

    let narrow = app.is_narrow_phone();
    div()
        .absolute()
        .bottom(px(if app.is_compact_viewport() { 16.0 } else { 24.0 }))
        .left(px(12.0))
        .right(px(12.0))
        .flex()
        .justify_center()
        .child(
            floating_card(theme)
                .max_w_full()
                .p(px(4.0))
                .flex()
                .items_center()
                .gap_1()
                .child(icon_btn(
                    "pres-prev",
                    Icon::ChevronLeft,
                    can_prev,
                    theme,
                    cx,
                    |t, cx| t.present_prev(cx),
                ))
                .child(
                    div()
                        .px(px(if narrow { 6.0 } else { 10.0 }))
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.accent)
                                .child(format!("{} / {total}", idx + 1)),
                        )
                        .when(!narrow, |d| {
                            d.child(
                                div()
                                    .max_w(px(260.0))
                                    .truncate()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(title),
                            )
                        }),
                )
                .child(icon_btn(
                    "pres-next",
                    Icon::ChevronRight,
                    can_next,
                    theme,
                    cx,
                    |t, cx| t.present_next(cx),
                ))
                .child(v_sep(theme))
                .child(icon_btn(
                    "pres-export-pdf",
                    Icon::ExportPdf,
                    true,
                    theme,
                    cx,
                    |t, cx| t.export_pdf(cx),
                ))
                .child(icon_btn(
                    "pres-exit",
                    Icon::Close,
                    true,
                    theme,
                    cx,
                    |t, cx| t.exit_presentation(cx),
                )),
        )
        .into_any_element()
}

/// Excalidraw-style left contextual properties card.
pub fn render_inspector(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let active_rgb = parse_hex_rgb(&app.style.stroke_color);
    let active_width = app.style.stroke_width;
    let filled = app.style.filled;
    let fill_style = app.style.fill_style;
    let stroke_style = app.style.stroke_style;
    let rough = app.style.rough;
    let rounded = app.style.rounded;
    let opacity = app.style.opacity;
    let show_corners = app.selected_has_corners();
    let show_arrow = app.tool == Tool::Arrow || app.selected_is_arrow();
    let show_font = app.tool == Tool::Text || app.selected_is_text();
    let active_font = app.style.font_family;
    let active_font_size = app.active_text_font_size();
    let arrow_start = app.active_arrow_start();
    let arrowhead = app.active_arrowhead();
    let has_selection = !app.selected_ids.is_empty();
    let multi_selected = app.selected_ids.len() >= 2;
    let has_group = app.has_grouped_selection();
    let is_locked = app.selection_is_locked();

    let compact = app.is_compact_viewport();
    let max_h = (app.last_viewport_size.y * 0.48).clamp(180.0, 420.0);
    floating_card(theme)
        .id("inspector-card")
        .absolute()
        .when(!compact, |d| d.top(px(66.0)).left(px(16.0)).w(px(214.0)))
        .when(compact, |d| {
            d.bottom(px(108.0))
                .left(px(12.0))
                .right(px(12.0))
                .max_h(px(max_h))
                .overflow_y_scroll()
        })
        .p_2p5()
        .flex()
        .flex_col()
        .gap_2()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        // Stroke color swatches
        .child(
            inspector_section("Stroke", theme).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .children(PALETTE.into_iter().enumerate().map(|(idx, swatch)| {
                        let selected = active_rgb == swatch.rgb
                            || (active_rgb == 0xe6e9f0 && swatch.rgb == 0x1e1e1e);
                        let c = swatch_hsla(swatch.rgb, theme);
                        div()
                            .id(("swatch", idx))
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(if selected {
                                theme.selection
                            } else {
                                gpui::transparent_black()
                            })
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_stroke_color(swatch.rgb, cx);
                            }))
                            .child(
                                div()
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded(px(5.0))
                                    .bg(c)
                                    .border_1()
                                    .border_color(theme.panel_border),
                            )
                    })),
            ),
        )
        // Background fill style
        .child(
            inspector_section("Background", theme).child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(seg_icon_btn(
                        "bg-none",
                        Icon::BgNone,
                        !filled,
                        theme,
                        cx,
                        |t, cx| {
                            if t.style.filled {
                                t.toggle_fill(cx);
                            }
                        },
                    ))
                    .child(seg_icon_btn(
                        "bg-hachure",
                        Icon::BgFill,
                        filled && fill_style == FillStyle::Hachure,
                        theme,
                        cx,
                        |t, cx| t.set_fill_style(FillStyle::Hachure, cx),
                    ))
                    .child(seg_icon_btn(
                        "bg-cross",
                        Icon::BgCross,
                        filled && fill_style == FillStyle::CrossHatch,
                        theme,
                        cx,
                        |t, cx| t.set_fill_style(FillStyle::CrossHatch, cx),
                    ))
                    .child(seg_icon_btn(
                        "bg-solid",
                        Icon::BgSolid,
                        filled && fill_style == FillStyle::Solid,
                        theme,
                        cx,
                        |t, cx| t.set_fill_style(FillStyle::Solid, cx),
                    )),
            ),
        )
        // Stroke width
        .child(
            inspector_section("Stroke width", theme).child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children({
                        let mut btns = Vec::with_capacity(STROKE_WIDTHS.len());
                        for (idx, (w, _)) in STROKE_WIDTHS.into_iter().enumerate() {
                            let selected = (active_width - w).abs() < 0.35;
                            let ic = match idx {
                                0 => Icon::StrokeThin,
                                1 => Icon::StrokeBold,
                                _ => Icon::StrokeHeavy,
                            };
                            let id = match idx {
                                0 => "sw-0",
                                1 => "sw-1",
                                _ => "sw-2",
                            };
                            btns.push(seg_icon_btn(id, ic, selected, theme, cx, move |t, cx| {
                                t.set_stroke_width(w, cx)
                            }));
                        }
                        btns
                    }),
            ),
        )
        // Stroke style (Solid / Dashed / Dotted)
        .child(
            inspector_section("Stroke style", theme).child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children({
                        let mut btns = Vec::with_capacity(StrokeStyle::ALL.len());
                        for (idx, st) in StrokeStyle::ALL.into_iter().enumerate() {
                            let ic = match st {
                                StrokeStyle::Solid => Icon::StrokeThin,
                                StrokeStyle::Dashed => Icon::StrokeDash,
                                StrokeStyle::Dotted => Icon::StrokeDot,
                            };
                            let id = match idx {
                                0 => "ss-solid",
                                1 => "ss-dash",
                                _ => "ss-dot",
                            };
                            btns.push(seg_icon_btn(
                                id,
                                ic,
                                stroke_style == st,
                                theme,
                                cx,
                                move |t, cx| t.set_stroke_style(st, cx),
                            ));
                        }
                        btns
                    }),
            ),
        )
        // Sloppiness (Clean vs Excalidraw Sketch)
        .child(
            inspector_section("Sloppiness", theme).child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(seg_icon_btn(
                        "sloppy-clean",
                        Icon::SloppyClean,
                        !rough,
                        theme,
                        cx,
                        |t, cx| {
                            if t.style.rough {
                                t.toggle_rough(cx);
                            }
                        },
                    ))
                    .child(seg_icon_btn(
                        "sloppy-sketch",
                        Icon::SloppySketch,
                        rough,
                        theme,
                        cx,
                        |t, cx| {
                            if !t.style.rough {
                                t.toggle_rough(cx);
                            }
                        },
                    ))
                    .when(show_corners, |d| {
                        d.child(v_sep(theme))
                            .child(seg_icon_btn(
                                "edge-sharp",
                                Icon::EdgeSharp,
                                !rounded,
                                theme,
                                cx,
                                |t, cx| t.set_rounded(false, cx),
                            ))
                            .child(seg_icon_btn(
                                "edge-round",
                                Icon::EdgeRound,
                                rounded,
                                theme,
                                cx,
                                |t, cx| t.set_rounded(true, cx),
                            ))
                    }),
            ),
        )
        // Opacity presets
        .child(
            inspector_section("Opacity", theme).child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children({
                        let mut btns = Vec::with_capacity(OPACITY_PRESETS.len());
                        for (idx, op) in OPACITY_PRESETS.into_iter().enumerate() {
                            let active = (opacity - op).abs() < 0.08;
                            let id = match idx {
                                0 => "op-25",
                                1 => "op-50",
                                2 => "op-75",
                                _ => "op-100",
                            };
                            let label = match idx {
                                0 => "25",
                                1 => "50",
                                2 => "75",
                                _ => "100",
                            };
                            btns.push(seg_text_btn(id, label, active, theme, cx, move |t, cx| {
                                t.set_opacity(op, cx)
                            }));
                        }
                        btns
                    }),
            ),
        )
        // Font family (when text tool or text element selected)
        .when(show_font, |d| {
            d.child(
                inspector_section("Font family", theme).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .children({
                            let mut btns = Vec::with_capacity(FontFamily::ALL.len());
                            for (idx, fam) in FontFamily::ALL.into_iter().enumerate() {
                                let selected = active_font == fam;
                                let fg = if selected { theme.accent } else { theme.text };
                                let id = match idx {
                                    0 => "font-hand",
                                    1 => "font-sans",
                                    _ => "font-mono",
                                };
                                btns.push(
                                    div()
                                        .id(id)
                                        .w(px(40.0))
                                        .h(px(30.0))
                                        .rounded(px(7.0))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family(fam.gpui_name())
                                        .text_sm()
                                        .text_color(fg)
                                        .bg(if selected {
                                            theme.surface_active
                                        } else {
                                            theme.surface_subtle
                                        })
                                        .border_1()
                                        .border_color(if selected {
                                            theme.selection
                                        } else {
                                            gpui::transparent_black()
                                        })
                                        .when(!selected, |el| el.hover(|s| s.bg(theme.surface_hover)))
                                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_font_family(fam, cx);
                                        }))
                                        .child(fam.sample()),
                                );
                            }
                            btns
                        }),
                ),
            )
            .child(
                inspector_section("Font size", theme).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .children({
                            let mut btns = Vec::with_capacity(FONT_SIZES.len());
                            for (idx, (sz, label)) in FONT_SIZES.into_iter().enumerate() {
                                let active = (active_font_size - sz).abs() < 1.5;
                                let id = match idx {
                                    0 => "fs-s",
                                    1 => "fs-m",
                                    2 => "fs-l",
                                    _ => "fs-xl",
                                };
                                btns.push(seg_text_btn(id, label, active, theme, cx, move |t, cx| {
                                    t.set_text_font_size(sz, cx)
                                }));
                            }
                            btns
                        }),
                ),
            )
        })
        // Arrowhead style (only when arrow tool or arrow element selected)
        .when(show_arrow, |d| {
            d.child(
                inspector_section("Arrowheads", theme).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(seg_text_btn(
                            "arrow-start",
                            "Start",
                            arrow_start,
                            theme,
                            cx,
                            |t, cx| t.toggle_arrow_start(cx),
                        ))
                        .child(seg_icon_btn(
                            "arrow-off",
                            Icon::LinePlain,
                            !arrowhead,
                            theme,
                            cx,
                            |t, cx| {
                                if t.active_arrowhead() {
                                    t.toggle_arrowhead(cx);
                                }
                            },
                        ))
                        .child(seg_icon_btn(
                            "arrow-on",
                            Icon::LineArrow,
                            arrowhead,
                            theme,
                            cx,
                            |t, cx| {
                                if !t.active_arrowhead() {
                                    t.toggle_arrowhead(cx);
                                }
                            },
                        )),
                ),
            )
        })
        // Layers, alignment, grouping & actions (only when ≥1 element selected)
        .when(has_selection, |d| {
            d.child(div().h(px(1.0)).w_full().bg(theme.panel_border))
                .when(multi_selected, |d| {
                    d.child(
                        inspector_section("Align", theme).child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(seg_text_btn("al-l", "L", false, theme, cx, |t, cx| {
                                    t.align_selected(AlignOp::Left, cx)
                                }))
                                .child(seg_text_btn("al-cx", "C", false, theme, cx, |t, cx| {
                                    t.align_selected(AlignOp::CenterX, cx)
                                }))
                                .child(seg_text_btn("al-r", "R", false, theme, cx, |t, cx| {
                                    t.align_selected(AlignOp::Right, cx)
                                }))
                                .child(seg_text_btn("al-t", "T", false, theme, cx, |t, cx| {
                                    t.align_selected(AlignOp::Top, cx)
                                }))
                                .child(seg_text_btn("al-cy", "M", false, theme, cx, |t, cx| {
                                    t.align_selected(AlignOp::CenterY, cx)
                                }))
                                .child(seg_text_btn("al-b", "B", false, theme, cx, |t, cx| {
                                    t.align_selected(AlignOp::Bottom, cx)
                                })),
                        ),
                    )
                })
                .child(
                    inspector_section("Layers & Group", theme).child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(seg_icon_btn(
                                "lay-back",
                                Icon::LayerBack,
                                false,
                                theme,
                                cx,
                                |t, cx| t.send_selected_to_back(cx),
                            ))
                            .child(seg_icon_btn(
                                "lay-front",
                                Icon::LayerFront,
                                false,
                                theme,
                                cx,
                                |t, cx| t.bring_selected_to_front(cx),
                            ))
                            .when(multi_selected, |d| {
                                d.child(seg_icon_btn(
                                    "act-group",
                                    Icon::Group,
                                    false,
                                    theme,
                                    cx,
                                    |t, cx| t.group_selected(cx),
                                ))
                            })
                            .when(has_group, |d| {
                                d.child(seg_icon_btn(
                                    "act-ungroup",
                                    Icon::Ungroup,
                                    false,
                                    theme,
                                    cx,
                                    |t, cx| t.ungroup_selected(cx),
                                ))
                            })
                            .child(seg_icon_btn(
                                "act-lock",
                                Icon::Lock(is_locked),
                                is_locked,
                                theme,
                                cx,
                                |t, cx| t.toggle_lock_selected(cx),
                            )),
                    ),
                )
                .child(
                    inspector_section("Actions", theme).child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(seg_icon_btn(
                                "act-copy",
                                Icon::Copy,
                                false,
                                theme,
                                cx,
                                |t, cx| t.copy_selected(cx),
                            ))
                            .child(seg_icon_btn(
                                "act-cut",
                                Icon::Cut,
                                false,
                                theme,
                                cx,
                                |t, cx| t.cut_selected(cx),
                            ))
                            .child(seg_icon_btn(
                                "act-dup",
                                Icon::Duplicate,
                                false,
                                theme,
                                cx,
                                |t, cx| t.duplicate_selected(cx),
                            ))
                            .child(
                                div()
                                    .id("act-del")
                                    .w(px(34.0))
                                    .h(px(30.0))
                                    .rounded(px(7.0))
                                    .cursor_pointer()
                                    .bg(theme.surface_subtle)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|s| s.bg(theme.danger_bg))
                                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.delete_selected(cx);
                                    }))
                                    .child(icon(Icon::Trash, 14.0, theme.danger)),
                            ),
                    ),
                )
        })
}

/// Excalidraw's iconic bottom-left paired pills: Zoom `[ - 100% + ]` + Undo/Redo `[ ↶ ↷ ]`.
pub fn render_bottom_left_controls(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let pct = (app.scene.viewport.zoom * 100.0).round() as i32;
    let can_undo = app.history.can_undo();
    let can_redo = app.history.can_redo();
    let compact = app.is_compact_viewport();
    let style_open = app.mobile_inspector_open;

    div()
        .absolute()
        .bottom(px(if compact { 62.0 } else { 16.0 }))
        .left(px(if compact { 12.0 } else { 16.0 }))
        .flex()
        .items_center()
        .gap(px(if compact { 8.0 } else { 10.0 }))
        .when(compact, |d| {
            d.child(
                floating_card(theme)
                    .id("btn-mobile-style")
                    .h(px(36.0))
                    .px_2p5()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .when(style_open, |el| {
                        el.bg(theme.surface_active).border_color(theme.selection)
                    })
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_mobile_inspector(cx);
                    }))
                    .child(
                        div()
                            .w(px(12.0))
                            .h(px(12.0))
                            .rounded_full()
                            .bg(swatch_hsla(parse_hex_rgb(&app.style.stroke_color), theme)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if style_open { theme.accent } else { theme.text })
                            .child("Style"),
                    ),
            )
        })
        .child(
            floating_card(theme)
                .p(px(3.0))
                .flex()
                .items_center()
                .gap(px(2.0))
                .when(!compact, |d| {
                    d.child(icon_btn("btn-zoom-out", Icon::Minus, true, theme, cx, |t, cx| {
                        t.zoom_by(1.0 / 1.2, None, cx);
                    }))
                })
                .child(
                    div()
                        .id("btn-zoom-reset")
                        .min_w(px(if compact { 44.0 } else { 50.0 }))
                        .h(px(30.0))
                        .px_1p5()
                        .rounded(px(7.0))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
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
                .when(!compact, |d| {
                    d.child(icon_btn("btn-zoom-in", Icon::Plus, true, theme, cx, |t, cx| {
                        t.zoom_by(1.2, None, cx);
                    }))
                }),
        )
        .child(
            floating_card(theme)
                .p(px(3.0))
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(icon_btn("btn-undo", Icon::Undo, can_undo, theme, cx, |t, cx| {
                    t.undo(cx);
                }))
                .child(icon_btn("btn-redo", Icon::Redo, can_redo, theme, cx, |t, cx| {
                    t.redo(cx);
                })),
        )
}

pub fn render_status_pill(
    app: &CanvasApp,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let count = app.scene.elements.len();
    let slides = app.slide_count();
    let selected = app.selected_ids.len();
    let text = if selected > 0 {
        format!("{selected} selected · {count} total")
    } else if slides > 0 {
        let s_word = if slides == 1 { "slide" } else { "slides" };
        format!("{slides} {s_word} · {count} objects")
    } else if count == 1 {
        "1 object".to_string()
    } else {
        format!("{count} objects")
    };

    let compact = app.is_compact_viewport();
    floating_card(theme)
        .absolute()
        .bottom(px(if compact { 62.0 } else { 16.0 }))
        .right(px(if compact { 12.0 } else { 16.0 }))
        .p(px(3.0))
        .flex()
        .items_center()
        .gap(px(2.0))
        .when(!compact, |d| {
            d.child(
                div()
                    .px_2p5()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child(text),
            )
            .child(v_sep(theme))
        })
        .child(icon_btn("btn-help", Icon::Help, true, theme, cx, |t, cx| {
            t.toggle_help(cx);
        }))
}

pub fn render_help_modal(
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
) -> impl IntoElement {
    let shortcuts = [
        ("H", "Hand (pan)"),
        ("V / 1", "Select & move"),
        ("R / 2", "Rectangle"),
        ("D / 3", "Diamond"),
        ("E / 4", "Ellipse"),
        ("A / 5", "Arrow / Line"),
        ("P / 6", "Freehand pen"),
        ("T / 7", "Text label"),
        ("F / 8", "Slide frame"),
        ("X / 9", "Eraser"),
        ("Q / L", "Lock active tool"),
        ("Ctrl+G / +Shift", "Group / Ungroup"),
        ("Ctrl+Shift+L", "Lock / Unlock item"),
        ("Ctrl+C / X / V / D", "Copy / Cut / Paste / Dup"),
        ("Ctrl+Shift+C", "Copy as SVG"),
        ("Ctrl+Z / Shift+Z", "Undo / Redo"),
        ("[ / ]", "Send back / Bring front"),
        ("Ctrl+'", "Toggle dot grid"),
        ("Shift+1 / Shift+2", "Zoom fit / selection"),
        ("Ctrl+Shift+P", "Present slides"),
        ("Ctrl+Shift+E", "Export slides as PDF"),
    ];

    div()
        .id("help-backdrop")
        .absolute()
        .inset_0()
        .bg(gpui::rgb(0x000000).alpha(if theme.dark { 0.45 } else { 0.25 }))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(cx.listener(|this, _, _, cx| {
            this.help_open = false;
            cx.notify();
        }))
        .child(
            floating_card(theme)
                .id("help-modal-card")
                .mx_3()
                .w_full()
                .max_w(px(380.0))
                .max_h(px(540.0))
                .overflow_y_scroll()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child("Keyboard shortcuts"),
                        )
                        .child(icon_btn("help-close", Icon::Close, true, theme, cx, |t, cx| {
                            t.help_open = false;
                            cx.notify();
                        })),
                )
                .child(
                    div().flex().flex_col().gap_1p5().children(
                        shortcuts.into_iter().map(|(k, desc)| {
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(div().text_color(theme.text_muted).child(desc))
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(5.0))
                                        .bg(theme.surface_subtle)
                                        .border_1()
                                        .border_color(theme.panel_border)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(k),
                                )
                        }),
                    ),
                ),
        )
}

fn seg_text_btn<T: Fn(&mut CanvasApp, &mut Context<CanvasApp>) + 'static>(
    id: &'static str,
    label: &'static str,
    active: bool,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
    handler: T,
) -> impl IntoElement + use<T> {
    div()
        .id(id)
        .px_2()
        .h(px(26.0))
        .rounded(px(7.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(if active { theme.accent } else { theme.text })
        .bg(if active {
            theme.surface_active
        } else {
            theme.surface_subtle
        })
        .border_1()
        .border_color(if active {
            theme.selection
        } else {
            gpui::transparent_black()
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

pub fn render_toast(toast: &Toast, theme: &CanvasTheme) -> impl IntoElement {
    let bg: Hsla = if toast.is_error {
        theme.danger_bg
    } else {
        theme.panel_bg
    };
    let border: Hsla = if toast.is_error {
        theme.danger
    } else {
        theme.panel_border
    };
    let text_color: Hsla = if toast.is_error {
        theme.danger
    } else {
        theme.text
    };

    div()
        .absolute()
        .bottom(px(110.0))
        .left(px(12.0))
        .right(px(12.0))
        .flex()
        .justify_center()
        .child(
            div()
                .max_w_full()
                .px_3p5()
                .py_1p5()
                .rounded(px(10.0))
                .bg(bg)
                .border_1()
                .border_color(border)
                .shadow_sm()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(text_color)
                .child(toast.message.clone()),
        )
}

fn floating_card(theme: &CanvasTheme) -> gpui::Div {
    div()
        .occlude()
        .rounded(px(11.0))
        .bg(theme.panel_bg)
        .border_1()
        .border_color(theme.panel_border)
        .shadow_md()
        .child(chrome_tracker())
}

fn v_sep(theme: &CanvasTheme) -> gpui::Div {
    div().w(px(1.0)).h(px(20.0)).mx_0p5().bg(theme.panel_border)
}

fn inspector_section(title: &'static str, theme: &CanvasTheme) -> gpui::Div {
    div().flex().flex_col().gap_1p5().child(
        div()
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.text_muted)
            .child(title),
    )
}

fn seg_icon_btn<T: Fn(&mut CanvasApp, &mut Context<CanvasApp>) + 'static>(
    id: &'static str,
    kind: Icon,
    active: bool,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
    handler: T,
) -> impl IntoElement + use<T> {
    let fg = if active { theme.accent } else { theme.text };
    div()
        .id(id)
        .w(px(34.0))
        .h(px(30.0))
        .rounded(px(7.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .bg(if active {
            theme.surface_active
        } else {
            theme.surface_subtle
        })
        .border_1()
        .border_color(if active {
            theme.selection
        } else {
            gpui::transparent_black()
        })
        .when(!active, |el| el.hover(|s| s.bg(theme.surface_hover)))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            handler(this, cx);
        }))
        .child(icon(kind, 15.0, fg))
}

fn icon_btn(
    id: &'static str,
    kind: Icon,
    enabled: bool,
    theme: &CanvasTheme,
    cx: &mut Context<CanvasApp>,
    handler: impl Fn(&mut CanvasApp, &mut Context<CanvasApp>) + 'static,
) -> impl IntoElement {
    let fg = if enabled {
        theme.text
    } else {
        theme.text_muted
    };
    div()
        .id(id)
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .justify_center()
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
        .when(!enabled, |el| el.opacity(0.38))
        .child(icon(kind, 15.0, fg))
}
