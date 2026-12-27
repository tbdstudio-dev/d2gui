use super::{
    CanvasArrow, CanvasShape,
    geometry::{dist_to_seg, seg_ends, self_loop_pts},
};
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(super) enum Route {
    Straight(Vec2, Vec2),
    Loop([Vec2; 5]),
}

#[derive(Resource, Default)]
pub(crate) struct ArrowRoutes {
    pub(super) paths: HashMap<(Entity, usize), Route>,
}

// Both drawing and picking must use exactly the same clipped endpoints.
pub(crate) fn route_arrows(
    arrows: Query<(Entity, &CanvasArrow)>,
    shapes: Query<(&Transform, &CanvasShape)>,
    changed_shapes: Query<(), (With<CanvasShape>, Or<(Changed<Transform>, Changed<CanvasShape>)>)>,
    changed_arrows: Query<(), Changed<CanvasArrow>>,
    mut removed_arrows: RemovedComponents<CanvasArrow>,
    mut removed_shapes: RemovedComponents<CanvasShape>,
    mut routes: ResMut<ArrowRoutes>,
) {
    let removed = removed_arrows.read().next().is_some() | removed_shapes.read().next().is_some();
    if !routes.is_added()
        && !removed
        && changed_shapes.is_empty()
        && changed_arrows.is_empty()
    {
        return;
    }
    let mut groups = HashMap::<_, Vec<_>>::new();
    for (entity, arrow) in &arrows {
        for (i, pair) in arrow.nodes.windows(2).enumerate() {
            let (a, b) = (pair[0].entity, pair[1].entity);
            groups
                .entry((a.min(b), a.max(b)))
                .or_default()
                .push((entity, i, a > b));
        }
    }
    routes.paths.clear();
    for ((a, b), mut group) in groups {
        let (Ok(start), Ok(end)) = (shapes.get(a), shapes.get(b)) else {
            continue;
        };
        group.sort_unstable();
        let count = group.len();
        for (index, (entity, i, reverse)) in group.into_iter().enumerate() {
            let route = if a == b {
                Route::Loop(self_loop_pts(start.0, start.1, index))
            } else {
                let Some((s, e)) = parallel_ends(start, end, index, count) else {
                    continue;
                };
                if reverse {
                    Route::Straight(e, s)
                } else {
                    Route::Straight(s, e)
                }
            };
            routes.paths.insert((entity, i), route);
        }
    }
}

fn parallel_ends(
    a: (&Transform, &CanvasShape),
    b: (&Transform, &CanvasShape),
    index: usize,
    count: usize,
) -> Option<(Vec2, Vec2)> {
    let (s, e) = seg_ends(a, b)?;
    if count == 1 {
        return Some((s, e));
    }
    let dir = (e - s).normalize_or_zero();
    let half_a = a.1.size * 0.5;
    let half_b = b.1.size * 0.5;
    let radius = half_a.min(half_b).min_element() * 0.8;
    let spread = (12. * (count - 1) as f32).min(radius);
    let offset = dir.perp() * spread * (2. * index as f32 / (count - 1) as f32 - 1.);
    let pa = a.0.translation.truncate();
    let pb = b.0.translation.truncate();
    // A container's internal connection uses the child's x coordinate.
    if (pb - pa).abs().cmple(half_a).all() || (pa - pb).abs().cmple(half_b).all() {
        return Some((s + offset, e + offset));
    }
    // Intersect each shifted parallel ray with its own rectangle.
    let exit = |half: Vec2, d: Vec2| {
        let distance = |h: f32, o: f32, v: f32| {
            if v.abs() < 1e-5 {
                f32::INFINITY
            } else {
                (h - v.signum() * o) / v.abs()
            }
        };
        distance(half.x, offset.x, d.x).min(distance(half.y, offset.y, d.y))
    };
    Some((
        pa + offset + dir * exit(half_a, dir),
        pb + offset - dir * exit(half_b, -dir),
    ))
}

impl ArrowRoutes {
    pub(super) fn hits(&self, cursor: Vec2) -> Vec<Entity> {
        let mut hits = Vec::new();
        for (&(entity, _), route) in &self.paths {
            let d = match route {
                Route::Straight(s, e) => dist_to_seg(cursor, *s, *e),
                Route::Loop(points) => points
                    .windows(2)
                    .map(|w| dist_to_seg(cursor, w[0], w[1]))
                    .fold(f32::INFINITY, f32::min),
            };
            if d <= 8. {
                hits.push((d, entity));
            }
        }
        hits.sort_by(|(d, a), (e, b)| d.total_cmp(e).then(a.cmp(b)));
        let mut unique = Vec::new();
        for (_, entity) in hits {
            if !unique.contains(&entity) {
                unique.push(entity);
            }
        }
        unique
    }
}
