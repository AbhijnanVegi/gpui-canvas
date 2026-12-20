use crate::geometry::{Rect, Vec2, dist_to_segment};
use crate::scene::{Element, ElementKind, Scene};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    ArrowStart,
    ArrowEnd,
}

/// Returns handle centers in world coordinates for a single selected element.
pub fn handle_positions(el: &Element, pad_world: f32) -> Vec<(Handle, Vec2)> {
    if let ElementKind::Arrow { start, end, .. } = el.kind {
        return vec![(Handle::ArrowStart, start), (Handle::ArrowEnd, end)];
    }
    let b = el.bounds().expand(pad_world);
    let cx = b.x + b.w * 0.5;
    let cy = b.y + b.h * 0.5;
    vec![
        (Handle::TopLeft, Vec2::new(b.left(), b.top())),
        (Handle::Top, Vec2::new(cx, b.top())),
        (Handle::TopRight, Vec2::new(b.right(), b.top())),
        (Handle::Right, Vec2::new(b.right(), cy)),
        (Handle::BottomRight, Vec2::new(b.right(), b.bottom())),
        (Handle::Bottom, Vec2::new(cx, b.bottom())),
        (Handle::BottomLeft, Vec2::new(b.left(), b.bottom())),
        (Handle::Left, Vec2::new(b.left(), cy)),
    ]
}

pub fn hit_test_handles(el: &Element, world_pos: Vec2, pad_world: f32, tol: f32) -> Option<Handle> {
    handle_positions(el, pad_world)
        .into_iter()
        .find(|(_, pos)| pos.distance(world_pos) <= tol)
        .map(|(h, _)| h)
}

/// Computes a new bounding rectangle when dragging `handle` to `target` (world space).
pub fn apply_resize_handle(orig: Rect, handle: Handle, target: Vec2, keep_aspect: bool) -> Rect {
    let r = orig.normalized();
    let mut left = r.left();
    let mut right = r.right();
    let mut top = r.top();
    let mut bottom = r.bottom();

    match handle {
        Handle::TopLeft => {
            left = target.x;
            top = target.y;
        }
        Handle::Top => {
            top = target.y;
        }
        Handle::TopRight => {
            right = target.x;
            top = target.y;
        }
        Handle::Right => {
            right = target.x;
        }
        Handle::BottomRight => {
            right = target.x;
            bottom = target.y;
        }
        Handle::Bottom => {
            bottom = target.y;
        }
        Handle::BottomLeft => {
            left = target.x;
            bottom = target.y;
        }
        Handle::Left => {
            left = target.x;
        }
        Handle::ArrowStart | Handle::ArrowEnd => return r,
    }

    let min_size = 6.0;
    if right - left < min_size {
        if matches!(handle, Handle::TopLeft | Handle::Left | Handle::BottomLeft) {
            left = right - min_size;
        } else {
            right = left + min_size;
        }
    }
    if bottom - top < min_size {
        if matches!(handle, Handle::TopLeft | Handle::Top | Handle::TopRight) {
            top = bottom - min_size;
        } else {
            bottom = top + min_size;
        }
    }

    let mut next = Rect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    };

    if keep_aspect
        && r.w > 1e-3
        && r.h > 1e-3
        && matches!(
            handle,
            Handle::TopLeft | Handle::TopRight | Handle::BottomRight | Handle::BottomLeft
        )
    {
        let aspect = r.w / r.h;
        let by_w_h = next.w / aspect;
        if by_w_h >= next.h {
            let dh = by_w_h - next.h;
            if matches!(handle, Handle::TopLeft | Handle::TopRight) {
                next.y -= dh;
            }
            next.h = by_w_h;
        } else {
            let new_w = next.h * aspect;
            let dw = new_w - next.w;
            if matches!(handle, Handle::TopLeft | Handle::BottomLeft) {
                next.x -= dw;
            }
            next.w = new_w;
        }
    }

    next
}

/// Returns IDs of all elements whose bounds intersect the marquee rectangle.
pub fn hit_test_marquee(scene: &Scene, marquee: Rect) -> Vec<u64> {
    let m = marquee.normalized();
    scene
        .elements
        .iter()
        .filter(|el| el.bounds().intersects(m))
        .map(|el| el.id)
        .collect()
}

/// Returns the topmost element id at `world_pos` using `tolerance` (in world units).
pub fn hit_test_scene(scene: &Scene, world_pos: Vec2, tolerance: f32) -> Option<u64> {
    scene
        .elements
        .iter()
        .rev()
        .find(|el| hit_test_element(el, world_pos, tolerance))
        .map(|el| el.id)
}

pub fn hit_test_element(el: &Element, p: Vec2, tolerance: f32) -> bool {
    let tol = tolerance.max(el.style.stroke_width * 0.5 + 4.0);
    match &el.kind {
        ElementKind::Rect { rect } => hit_test_rect(*rect, p, el.style.filled, tol),
        ElementKind::Diamond { rect } => hit_test_diamond(*rect, p, el.style.filled, tol),
        ElementKind::Ellipse { rect } => hit_test_ellipse(*rect, p, el.style.filled, tol),
        ElementKind::Freehand { points } => hit_test_polyline(points, p, tol),
        ElementKind::Arrow { start, end, .. } => dist_to_segment(p, *start, *end) <= tol,
        ElementKind::Text { .. } => el.bounds().expand(6.0).contains(p),
        ElementKind::Frame { rect, title } => hit_test_frame(*rect, title, p, tol),
    }
}

fn hit_test_diamond(rect: Rect, p: Vec2, filled: bool, tol: f32) -> bool {
    let r = rect.normalized();
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let rx = (r.w * 0.5).max(1.0);
    let ry = (r.h * 0.5).max(1.0);
    if filled && ((p.x - cx).abs() / rx + (p.y - cy).abs() / ry) <= 1.0 + tol / rx.min(ry) {
        return true;
    }
    let top = Vec2::new(cx, r.top());
    let right = Vec2::new(r.right(), cy);
    let bottom = Vec2::new(cx, r.bottom());
    let left = Vec2::new(r.left(), cy);
    dist_to_segment(p, top, right) <= tol
        || dist_to_segment(p, right, bottom) <= tol
        || dist_to_segment(p, bottom, left) <= tol
        || dist_to_segment(p, left, top) <= tol
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapGuide {
    pub vertical: bool,
    pub pos: f32,
}

/// Computes snapping adjustment delta and visual guide lines when moving `moving` near other elements.
pub fn compute_snap(
    scene: &Scene,
    moving_ids: &[u64],
    moving_bounds: Rect,
    threshold: f32,
) -> (Vec2, Vec<SnapGuide>) {
    let mb = moving_bounds.normalized();
    let m_xs = [mb.left(), mb.center().x, mb.right()];
    let m_ys = [mb.top(), mb.center().y, mb.bottom()];

    let mut best_dx: Option<(f32, f32)> = None; // (abs_dist, signed_delta_and_guide_pos)
    let mut best_x_pos = 0.0_f32;
    let mut best_dy: Option<(f32, f32)> = None;
    let mut best_y_pos = 0.0_f32;

    for el in &scene.elements {
        if moving_ids.contains(&el.id) || matches!(el.kind, ElementKind::Frame { .. }) {
            continue;
        }
        let b = el.bounds();
        let xs = [b.left(), b.center().x, b.right()];
        let ys = [b.top(), b.center().y, b.bottom()];

        for &mx in &m_xs {
            for &tx in &xs {
                let d = tx - mx;
                let ad = d.abs();
                if ad <= threshold && best_dx.is_none_or(|(prev, _)| ad < prev) {
                    best_dx = Some((ad, d));
                    best_x_pos = tx;
                }
            }
        }
        for &my in &m_ys {
            for &ty in &ys {
                let d = ty - my;
                let ad = d.abs();
                if ad <= threshold && best_dy.is_none_or(|(prev, _)| ad < prev) {
                    best_dy = Some((ad, d));
                    best_y_pos = ty;
                }
            }
        }
    }

    let mut guides = Vec::new();
    let dx = if let Some((_, d)) = best_dx {
        guides.push(SnapGuide {
            vertical: true,
            pos: best_x_pos,
        });
        d
    } else {
        0.0
    };
    let dy = if let Some((_, d)) = best_dy {
        guides.push(SnapGuide {
            vertical: false,
            pos: best_y_pos,
        });
        d
    } else {
        0.0
    };
    (Vec2::new(dx, dy), guides)
}

fn hit_test_frame(rect: Rect, title: &str, p: Vec2, tol: f32) -> bool {
    let r = rect.normalized();
    let label_w = (title.chars().count().max(6) as f32 * 8.0 + 16.0).min(r.w.max(80.0));
    let label_rect = Rect {
        x: r.left(),
        y: r.top() - 28.0,
        w: label_w,
        h: 28.0,
    };
    if label_rect.contains(p) {
        return true;
    }
    hit_test_rect(r, p, false, tol)
}

fn hit_test_rect(rect: Rect, p: Vec2, filled: bool, tol: f32) -> bool {
    let r = rect.normalized();
    if filled {
        return r.expand(tol * 0.5).contains(p);
    }
    let tl = Vec2::new(r.left(), r.top());
    let tr = Vec2::new(r.right(), r.top());
    let br = Vec2::new(r.right(), r.bottom());
    let bl = Vec2::new(r.left(), r.bottom());

    dist_to_segment(p, tl, tr) <= tol
        || dist_to_segment(p, tr, br) <= tol
        || dist_to_segment(p, br, bl) <= tol
        || dist_to_segment(p, bl, tl) <= tol
}

fn hit_test_ellipse(rect: Rect, p: Vec2, filled: bool, tol: f32) -> bool {
    let r = rect.normalized();
    let rx = (r.w * 0.5).max(1.0);
    let ry = (r.h * 0.5).max(1.0);
    let c = r.center();
    let dx = p.x - c.x;
    let dy = p.y - c.y;

    let norm = ((dx * dx) / (rx * rx) + (dy * dy) / (ry * ry)).sqrt();
    if filled {
        return norm <= 1.0 + tol / rx.min(ry);
    }

    // Approximate signed distance to ellipse perimeter.
    let outer = ((dx * dx) / ((rx + tol) * (rx + tol)) + (dy * dy) / ((ry + tol) * (ry + tol))).sqrt();
    let inner_rx = (rx - tol).max(0.1);
    let inner_ry = (ry - tol).max(0.1);
    let inner = ((dx * dx) / (inner_rx * inner_rx) + (dy * dy) / (inner_ry * inner_ry)).sqrt();
    outer <= 1.0 && inner >= 1.0
}

fn hit_test_polyline(points: &[Vec2], p: Vec2, tol: f32) -> bool {
    match points.len() {
        0 => false,
        1 => points[0].distance(p) <= tol,
        _ => points
            .windows(2)
            .any(|seg| dist_to_segment(p, seg[0], seg[1]) <= tol),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Style;

    fn rect_el(id: u64, x: f32, y: f32, w: f32, h: f32, filled: bool) -> Element {
        Element {
            id,
            kind: ElementKind::Rect {
                rect: Rect { x, y, w, h },
            },
            style: Style {
                filled,
                ..Default::default()
            },
            group_id: None,
            locked: false,
        }
    }

    #[test]
    fn rect_stroked_vs_filled_hit() {
        let stroked = rect_el(1, 0.0, 0.0, 100.0, 80.0, false);
        assert!(hit_test_element(&stroked, Vec2::new(50.0, 0.0), 6.0));
        assert!(!hit_test_element(&stroked, Vec2::new(50.0, 40.0), 6.0));

        let filled = rect_el(2, 0.0, 0.0, 100.0, 80.0, true);
        assert!(hit_test_element(&filled, Vec2::new(50.0, 40.0), 6.0));
    }

    #[test]
    fn ellipse_edge_and_fill() {
        let el = Element {
            id: 1,
            kind: ElementKind::Ellipse {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 60.0,
                },
            },
            style: Style::default(),
            group_id: None,
            locked: false,
        };
        assert!(hit_test_element(&el, Vec2::new(100.0, 30.0), 6.0));
        assert!(!hit_test_element(&el, Vec2::new(50.0, 30.0), 6.0));
    }

    #[test]
    fn topmost_wins_in_scene() {
        let mut scene = Scene::default();
        let bottom = scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            },
            Style {
                filled: true,
                ..Default::default()
            },
        );
        let top = scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 20.0,
                    y: 20.0,
                    w: 100.0,
                    h: 100.0,
                },
            },
            Style {
                filled: true,
                ..Default::default()
            },
        );
        assert_eq!(hit_test_scene(&scene, Vec2::new(50.0, 50.0), 6.0), Some(top));
        assert_eq!(
            hit_test_scene(&scene, Vec2::new(10.0, 10.0), 6.0),
            Some(bottom)
        );
    }

    #[test]
    fn freehand_and_arrow_proximity() {
        let free = Element {
            id: 1,
            kind: ElementKind::Freehand {
                points: vec![Vec2::new(0.0, 0.0), Vec2::new(50.0, 0.0), Vec2::new(50.0, 50.0)],
            },
            style: Style::default(),
            group_id: None,
            locked: false,
        };
        assert!(hit_test_element(&free, Vec2::new(52.0, 25.0), 6.0));
        assert!(!hit_test_element(&free, Vec2::new(10.0, 40.0), 6.0));

        let arrow = Element {
            id: 2,
            kind: ElementKind::Arrow {
                start: Vec2::new(0.0, 0.0),
                end: Vec2::new(100.0, 100.0),
                arrow_start: false,
                arrowhead: true,
            },
            style: Style::default(),
            group_id: None,
            locked: false,
        };
        assert!(hit_test_element(&arrow, Vec2::new(50.0, 52.0), 6.0));
        assert!(!hit_test_element(&arrow, Vec2::new(90.0, 10.0), 6.0));
    }

    #[test]
    fn handle_hit_and_resize_and_marquee() {
        let mut scene = Scene::default();
        let id = scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 10.0,
                    y: 20.0,
                    w: 100.0,
                    h: 50.0,
                },
            },
            Style::default(),
        );
        let el = scene.find(id).unwrap();
        assert_eq!(
            hit_test_handles(el, Vec2::new(118.0, 78.0), 8.0, 10.0),
            Some(Handle::BottomRight)
        );
        let resized = apply_resize_handle(
            el.bounds(),
            Handle::BottomRight,
            Vec2::new(160.0, 120.0),
            false,
        );
        assert_eq!(resized.w, 150.0);
        assert_eq!(resized.h, 100.0);

        let hits = hit_test_marquee(
            &scene,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 50.0,
                h: 50.0,
            },
        );
        assert_eq!(hits, vec![id]);
    }

    #[test]
    fn diamond_hit_and_snap_guides() {
        let mut scene = Scene::default();
        let d = scene.push_element(
            ElementKind::Diamond {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            },
            Style::default(),
        );
        let el = scene.find(d).unwrap();
        assert!(hit_test_element(el, Vec2::new(75.0, 25.0), 6.0));
        assert!(!hit_test_element(el, Vec2::new(5.0, 5.0), 6.0));

        let (delta, guides) = compute_snap(
            &scene,
            &[999],
            Rect {
                x: 104.0,
                y: 0.0,
                w: 50.0,
                h: 50.0,
            },
            6.0,
        );
        assert_eq!(delta.x, -4.0);
        assert_eq!(delta.y, 0.0);
        assert!(!guides.is_empty());
    }
}
