use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::canvas::CanvasShape;

pub(super) fn cursor_world(
    window_q: &Query<&Window, With<PrimaryWindow>>,
    camera_q: &Query<(&Camera, &GlobalTransform)>,
) -> Option<Vec2> {
    let (Ok(win), Ok((cam, cam_tf))) = (window_q.single(), camera_q.single()) else {
        return None;
    };
    cam.viewport_to_world_2d(cam_tf, win.cursor_position()?)
        .ok()
}

pub(super) fn seg_ends(
    a: (&Transform, &CanvasShape),
    b: (&Transform, &CanvasShape),
) -> Option<(Vec2, Vec2)> {
    let (pa, pb) = (a.0.translation.truncate(), b.0.translation.truncate());
    let dir = pb - pa;

    let (ha, hb) = (a.1.size * 0.5, b.1.size * 0.5);
    // A connection from a container to a descendant starts on the inner side.
    if a.1.is_container() && (dir.abs() + hb).cmple(ha).all() {
        return Some((Vec2::new(pb.x, pa.y + ha.y - 24.), pb + Vec2::Y * hb.y));
    }
    if b.1.is_container() && (dir.abs() + ha).cmple(hb).all() {
        return Some((pa + Vec2::Y * ha.y, Vec2::new(pa.x, pb.y + hb.y - 24.)));
    }
    if dir.length_squared() < 1. {
        return None;
    }
    let (s, e) = (clip_edge(pa, dir, ha), clip_edge(pb, -dir, hb));
    ((e - s).dot(dir) > 0.0).then_some((s, e))
}

pub(super) fn self_loop_pts(tf: &Transform, sh: &CanvasShape, idx: usize) -> [Vec2; 5] {
    let pos = tf.translation.truncate();
    let h = sh.size * 0.5;
    let exp = 28.0 + (idx as f32) * 16.0;
    let yo = (h.y * 0.45 - (idx as f32) * 12.0).max(-h.y * 0.7);
    let xo = (h.x * 0.35 - (idx as f32) * 12.0).max(-h.x * 0.7);
    [
        pos + Vec2::new(h.x, yo),
        pos + Vec2::new(h.x + exp, yo),
        pos + Vec2::new(h.x + exp, h.y + exp),
        pos + Vec2::new(xo, h.y + exp),
        pos + Vec2::new(xo, h.y),
    ]
}

pub(super) fn dist_to_seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if 1e-4 >= len_sq {
        return p.distance(a);
    }
    p.distance(a + ab * ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0))
}

pub(super) fn clip_edge(center: Vec2, dir: Vec2, half: Vec2) -> Vec2 {
    let tx = if dir.x.abs() > 1e-4 {
        half.x / dir.x.abs()
    } else {
        f32::INFINITY
    };
    let ty = if dir.y.abs() > 1e-4 {
        half.y / dir.y.abs()
    } else {
        f32::INFINITY
    };
    center + dir * tx.min(ty)
}

pub(super) fn parse_hex_color(hex: &str) -> Option<Color> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color::srgb_u8(r, g, b))
}
