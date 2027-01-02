//! Container membership uses stable IDs. Positions stay in canvas coordinates,
//! so edge endpoints and document snapshots use the same coordinate system.
use super::{
    CanvasShape,
    shape::{self, DEFAULT_SHAPE_SIZE, ShapeKind},
};
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

const PAD: f32 = 22.;
const HEADER: f32 = 24.;
const GAP: f32 = 48.;

pub(crate) fn eligible<'a>(
    shape: &CanvasShape,
    shapes: impl Iterator<Item = &'a CanvasShape>,
) -> Vec<&'a CanvasShape> {
    let all: Vec<_> = shapes.collect();
    let excluded = subtree(&shape.id, all.iter().copied());
    all.into_iter()
        .filter(|s| matches!(s.kind, ShapeKind::Basic(_)) && !excluded.contains(&s.id))
        .collect()
}

fn subtree<'a>(id: &str, shapes: impl Iterator<Item = &'a CanvasShape>) -> HashSet<String> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for s in shapes {
        if let Some(parent) = &s.parent_id {
            children.entry(parent).or_default().push(&s.id);
        }
    }
    let mut result = HashSet::new();
    let mut stack = vec![id];
    while let Some(key) = stack.pop() {
        if result.insert(key.to_owned())
            && let Some(group) = children.get(key)
        {
            stack.extend(group.iter().copied());
        }
    }
    result
}

pub(super) fn translate(world: &mut World, id: &str, delta: Vec2) -> HashSet<String> {
    let group = subtree(id, world.query::<&CanvasShape>().iter(world));
    for (s, mut tf) in world
        .query::<(&CanvasShape, &mut Transform)>()
        .iter_mut(world)
    {
        if group.contains(&s.id) {
            tf.translation += delta.extend(0.);
        }
    }
    group
}

pub(super) fn move_to(world: &mut World, id: &str, to: Vec2) -> Option<Vec2> {
    let entity = shape::lookup(world, id)?;
    let from = world.get::<Transform>(entity)?.translation.truncate();
    if from != to {
        translate(world, id, to - from);
        fit_branch(world, id, &mut HashSet::new());
    }
    Some(from)
}

// Recompute bottom-up, including on undo and after restoring browser positions.
// Keep a fixed centre during child drags. Container meshes sit below edges (z=1).
pub(super) fn fit(world: &mut World) {
    fit_changed(
        world,
        HashSet::new(),
        &HashSet::new(),
        &mut HashSet::new(),
        None,
    );
}

pub(super) fn fit_branch(world: &mut World, id: &str, affected: &mut HashSet<String>) {
    fit_changed(world, HashSet::new(), &HashSet::new(), affected, Some(id));
}

// Record automatic rows before removing a member. After removal a gap is
// indistinguishable from spacing the user deliberately made by dragging.
fn automatic_rows(world: &mut World, mut parent: Option<String>) -> HashSet<String> {
    let mut rows = HashSet::new();
    while let Some(id) = parent {
        let children = row_items(world, &id);
        if children.windows(2).all(|pair| {
            let (_, left, width) = &pair[0];
            let (_, right, next_width) = &pair[1];
            (right.y - left.y).abs() < 0.01
                && (right.x - left.x - (width + next_width) * 0.5 - GAP).abs() < 0.01
        }) {
            rows.insert(id.clone());
        }
        parent =
            shape::lookup(world, &id).and_then(|e| world.get::<CanvasShape>(e)?.parent_id.clone());
    }
    rows
}

fn row_items(world: &mut World, parent: &str) -> Vec<(String, Vec2, f32)> {
    let mut children: Vec<_> = world
        .query::<(&CanvasShape, &Transform)>()
        .iter(world)
        .filter(|(s, _)| s.parent_id.as_deref() == Some(parent))
        .map(|(s, t)| (s.id.clone(), t.translation.truncate(), s.size.x))
        .collect();
    children.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    children
}

fn close_gaps(world: &mut World, parent: &str, affected: &mut HashSet<String>) {
    let mut right_edge: Option<f32> = None;
    for (id, pos, width) in row_items(world, parent) {
        let left = pos.x - width * 0.5;
        let mut shift = 0.;
        if let Some(edge) = right_edge {
            shift = (left - edge - GAP).max(0.);
            if shift > 0.01 {
                affected.extend(translate(world, &id, Vec2::NEG_X * shift));
            }
        }
        right_edge = Some(left + width - shift);
    }
}

// Only membership changes recenter the affected containers. Ordinary drags
// leave their centres fixed so that reversing a move restores exact bounds.
fn fit_changed(
    world: &mut World,
    mut changed: HashSet<String>,
    rows: &HashSet<String>,
    affected: &mut HashSet<String>,
    branch: Option<&str>,
) {
    // Membership changes can touch two ancestor chains. Dragging a subtree
    // leaves all relative bounds below its root unchanged.
    let mut scope = HashSet::new();
    for root in changed.iter().map(String::as_str).chain(branch) {
        let mut id = Some(root.to_owned());
        while let Some(key) = id {
            if !scope.insert(key.clone()) {
                break;
            }
            id = shape::lookup(world, &key)
                .and_then(|e| world.get::<CanvasShape>(e)?.parent_id.clone());
        }
    }
    let all = branch.is_none() && changed.is_empty();
    let mut groups: HashMap<String, Vec<Entity>> = HashMap::new();
    let mut basic = Vec::new();
    for (e, s) in world.query::<(Entity, &CanvasShape)>().iter(world) {
        if let Some(p) = &s.parent_id
            && (all || scope.contains(p))
        {
            groups.entry(p.clone()).or_default().push(e);
        }
        if (all || scope.contains(&s.id)) && matches!(s.kind, ShapeKind::Basic(_)) {
            basic.push(e);
        }
    }
    let mut pending: HashSet<_> = basic.into_iter().collect();
    while !pending.is_empty() {
        let ready: Vec<_> = pending
            .iter()
            .copied()
            .filter(|e| {
                let s = world.get::<CanvasShape>(*e).unwrap();
                groups
                    .get(&s.id)
                    .is_none_or(|children| children.iter().all(|c| !pending.contains(c)))
            })
            .collect();
        if ready.is_empty() {
            break;
        }
        for e in ready {
            pending.remove(&e);
            let current = world.get::<CanvasShape>(e).unwrap();
            if changed.contains(&current.id) {
                let key = current.id.clone();
                if let Some(p) = &current.parent_id {
                    changed.insert(p.clone());
                }
                if rows.contains(&key) {
                    close_gaps(world, &key, affected);
                }
                center_on_children(world, &key);
                affected.insert(key);
            }
            let shape = world.get::<CanvasShape>(e).unwrap();
            let tf = world.get::<Transform>(e).unwrap();
            let mut size = DEFAULT_SHAPE_SIZE;
            let mut z = tf.translation.z;
            if let Some(children) = groups.get(&shape.id) {
                z = -2.;
                let center = tf.translation.truncate() - Vec2::Y * HEADER * 0.5;
                for &child in children {
                    let child_tf = world.get::<Transform>(child).unwrap();
                    let half = world.get::<CanvasShape>(child).unwrap().size * 0.5;
                    let ext =
                        (child_tf.translation.truncate() - center).abs() + half + Vec2::splat(PAD);
                    size = size.max(ext * 2. + Vec2::Y * HEADER);
                    z = z.min(child_tf.translation.z - 2.);
                }
            } else if z < 0. {
                z = 10.;
            }
            if shape.size != size || tf.translation.z != z {
                affected.insert(shape.id.clone());
            }
            if shape.size != size {
                let mut next = shape.clone();
                next.size = size;
                shape::refresh_shape(world, e, next);
            }
            world.get_mut::<Transform>(e).unwrap().translation.z = z;
        }
    }
}

pub(super) fn reparent(
    world: &mut World,
    e: Entity,
    parent: Option<String>,
    affected: &mut HashSet<String>,
) -> bool {
    let Some(s) = world.get::<CanvasShape>(e).cloned() else {
        return false;
    };
    if s.parent_id == parent {
        return false;
    }
    let id = s.id.clone();
    let size = s.size;
    let old = world.get::<Transform>(e).unwrap().translation.truncate();
    let mut target = old;
    if let Some(p) = &parent {
        if !eligible(&s, world.query::<&CanvasShape>().iter(world))
            .iter()
            .any(|c| c.id == *p)
        {
            return false;
        }
        let mut right = None::<f32>;
        for (other, t) in world.query::<(&CanvasShape, &Transform)>().iter(world) {
            if other.id == *p {
                target = t.translation.truncate() - Vec2::Y * HEADER * 0.5;
            }
            if other.parent_id.as_ref() == Some(p) {
                let edge = t.translation.x + other.size.x * 0.5;
                right = Some(right.map_or(edge, |r| r.max(edge)));
            }
        }
        if let Some(x) = right {
            target.x = x + GAP + size.x * 0.5;
        }
    } else {
        let mut ancestor = s.parent_id.clone();
        while let Some(p) = ancestor {
            let Some((outer, t)) = world
                .query::<(&CanvasShape, &Transform)>()
                .iter(world)
                .find(|(s, _)| s.id == p)
            else {
                break;
            };
            target = t.translation.truncate() + Vec2::X * ((outer.size.x + size.x) * 0.5 + GAP);
            ancestor = outer.parent_id.clone();
        }
        // Search down the right side of the old group for a free landing spot.
        let mut obstacles = world
            .query::<(&CanvasShape, &Transform)>()
            .iter(world)
            .filter(|(s, _)| s.parent_id.is_none())
            .map(|(s, t)| (t.translation.truncate(), s.size))
            .collect::<Vec<_>>();
        obstacles.sort_by(|a, b| (b.0.y + b.1.y * 0.5).total_cmp(&(a.0.y + a.1.y * 0.5)));
        for (pos, other_size) in obstacles {
            let clearance = (size + other_size) * 0.5 + Vec2::splat(PAD);
            if (target - pos).abs().cmplt(clearance).all() {
                target.y = pos.y - clearance.y;
            }
        }
    }
    let rows = automatic_rows(world, s.parent_id.clone());
    let mut moved = world.get_mut::<CanvasShape>(e).unwrap();
    moved.parent_id = parent.clone();
    if parent.is_some()
        && let ShapeKind::Text(text) = &mut moved.kind
    {
        text.near = None;
    }
    affected.extend(translate(world, &id, target - old));
    fit_changed(
        world,
        parent.into_iter().chain(s.parent_id).collect(),
        &rows,
        affected,
        None,
    );
    true
}

fn center_on_children(world: &mut World, id: &str) {
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = -min;
    let mut parent = None;
    for (e, s, t) in world
        .query::<(Entity, &CanvasShape, &Transform)>()
        .iter(world)
    {
        if s.id == id {
            parent = Some(e);
        }
        if s.parent_id.as_deref() == Some(id) {
            let pos = t.translation.truncate();
            min = min.min(pos - s.size * 0.5);
            max = max.max(pos + s.size * 0.5);
        }
    }
    if let Some(e) = parent
        && min.is_finite()
    {
        let mut tf = world.get_mut::<Transform>(e).unwrap();
        tf.translation = ((min + max + Vec2::Y * HEADER) * 0.5).extend(tf.translation.z);
    }
}

pub(super) fn delete_and_promote(world: &mut World, e: Entity, affected: &mut HashSet<String>) {
    let s = world.get::<CanvasShape>(e).unwrap();
    let (id, parent) = (s.id.clone(), s.parent_id.clone());
    let rows = automatic_rows(world, parent.clone());
    for mut child in world.query::<&mut CanvasShape>().iter_mut(world) {
        if child.parent_id.as_ref() == Some(&id) {
            affected.insert(child.id.clone());
            child.parent_id = parent.clone();
        }
    }
    world.despawn(e);
    if let Some(parent) = parent {
        fit_changed(world, HashSet::from([parent]), &rows, affected, None);
    }
}

// Lay out each imported subtree as a single block before positioning siblings.
pub(super) fn initial_positions(shapes: &mut [CanvasShape]) -> HashMap<String, Vec2> {
    fn arrange(
        shapes: &mut [CanvasShape],
        parent: Option<&str>,
        positions: &mut HashMap<String, Vec2>,
    ) -> Vec2 {
        let children: Vec<_> = shapes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.parent_id.as_deref() == parent)
            .map(|(i, _)| i)
            .collect();
        if children.is_empty() {
            return Vec2::ZERO;
        }
        let mut width = 0.;
        let mut height = 0_f32;
        for &i in &children {
            let id = shapes[i].id.clone();
            let size = arrange(shapes, Some(&id), positions);
            if size != Vec2::ZERO {
                shapes[i].size = size;
            }
            width += shapes[i].size.x + GAP;
            height = height.max(shapes[i].size.y);
        }
        width -= GAP;
        let mut x = -width * 0.5;
        for i in children {
            let s = &shapes[i];
            positions.insert(
                s.id.clone(),
                Vec2::new(
                    x + s.size.x * 0.5,
                    if parent.is_some() { -HEADER * 0.5 } else { 0. },
                ),
            );
            x += s.size.x + GAP;
        }
        Vec2::new(width + 2. * PAD, height + 2. * PAD + HEADER)
    }
    let mut local = HashMap::new();
    arrange(shapes, None, &mut local);
    let mut result = HashMap::new();
    for s in shapes.iter() {
        let mut pos = local[&s.id];
        let mut parent = s.parent_id.as_ref();
        while let Some(p) = parent {
            pos += local[p];
            parent = shapes
                .iter()
                .find(|v| &v.id == p)
                .and_then(|v| v.parent_id.as_ref());
        }
        result.insert(s.id.clone(), pos);
    }
    result
}
