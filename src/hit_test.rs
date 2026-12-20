use crate::geometry::{Rect, Vec2, dist_to_segment};
use crate::scene::{Element, ElementKind, Scene};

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
        ElementKind::Ellipse { rect } => hit_test_ellipse(*rect, p, el.style.filled, tol),
        ElementKind::Freehand { points } => hit_test_polyline(points, p, tol),
        ElementKind::Arrow { start, end, .. } => dist_to_segment(p, *start, *end) <= tol,
        ElementKind::Text { .. } => el.bounds().expand(6.0).contains(p),
    }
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
        };
        assert!(hit_test_element(&free, Vec2::new(52.0, 25.0), 6.0));
        assert!(!hit_test_element(&free, Vec2::new(10.0, 40.0), 6.0));

        let arrow = Element {
            id: 2,
            kind: ElementKind::Arrow {
                start: Vec2::new(0.0, 0.0),
                end: Vec2::new(100.0, 100.0),
                arrowhead: true,
            },
            style: Style::default(),
        };
        assert!(hit_test_element(&arrow, Vec2::new(50.0, 52.0), 6.0));
        assert!(!hit_test_element(&arrow, Vec2::new(90.0, 10.0), 6.0));
    }
}
