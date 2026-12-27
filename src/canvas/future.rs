//! Read-only preview of steps after the active page. These entities deliberately
//! lack CanvasShape / CanvasArrow, so editing and serialization cannot see them.
use super::{
    action::boards::{Boards, InheritedStep, Kind},
    *,
};
use std::collections::HashMap;

#[derive(Component)]
pub(crate) struct FutureShape {
    pub shape: CanvasShape,
    pub index: usize,
}
#[derive(Component)]
pub(crate) struct FutureArrow(pub CanvasArrow);

pub(super) fn sync(
    mut commands: Commands,
    boards: Res<Boards>,
    assets: Res<arrow::ArrowHeadAssets>,
    old: Query<Entity, Or<(With<FutureShape>, With<FutureArrow>)>>,
    shapes: Query<(Entity, &CanvasShape, &Transform)>,
) {
    if !boards.is_changed() {
        return;
    }
    for e in &old {
        commands.entity(e).try_despawn();
    }
    if boards.kind != Some(Kind::Steps) || boards.active >= boards.pages.len() {
        return;
    }
    let Some((future, arrows)) = import::future_items(&boards) else {
        return;
    };
    let mut ids = HashMap::new();
    let mut right = 0f32;
    for (e, s, t) in &shapes {
        ids.insert(s.id.clone(), e);
        right = right.max(t.translation.x + s.size.x / 2.);
    }
    for (index, shape) in future {
        let pos = boards
            .step_positions
            .get(&shape.id)
            .copied()
            .unwrap_or_else(|| Vec3::new(right + 35. + shape.size.x / 2., 0., 0.));
        right = right.max(pos.x + shape.size.x / 2.);
        let id = shape.id.clone();
        let entity = commands
            .spawn((
                FutureShape { shape, index },
                InheritedStep,
                Transform::from_xyz(pos.x, pos.y, 5.),
                Visibility::Inherited,
                Pickable::IGNORE,
            ))
            .id();
        commands.queue(move |world: &mut World| shape::spawn_visuals(world, entity));
        ids.insert(id, entity);
    }
    for a in arrows {
        let Some(nodes) = a
            .shape_ids
            .into_iter()
            .map(|shape_id| {
                Some(ArrowNode {
                    entity: *ids.get(&shape_id)?,
                    shape_id,
                })
            })
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let edge = CanvasArrow {
            nodes,
            label: a.label,
            direction: a.direction,
            style: a.style,
        };
        arrow::spawn_visuals(
            &mut commands,
            &assets,
            edge.nodes.len().saturating_sub(1),
            edge.label.clone().unwrap_or_default(),
            (FutureArrow(edge), InheritedStep),
        );
    }
}
