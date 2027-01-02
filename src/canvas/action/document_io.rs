use super::*;
use std::collections::HashMap;

use crate::canvas::document::{ArrowData, ShapeData};

#[cfg(test)]
thread_local! {
    pub(super) static CAPTURES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl CanvasDocument {
    pub(in crate::canvas) fn capture(world: &mut World) -> Self {
        #[cfg(test)]
        CAPTURES.set(CAPTURES.get() + 1);
        Self {
            boards: world
                .get_resource::<boards::Boards>()
                .cloned()
                .unwrap_or_default(),
            shapes: world
                .query::<(&CanvasShape, &Transform)>()
                .iter(world)
                .map(|(s, t)| ShapeData {
                    shape: s.clone(),
                    position: t.translation,
                })
                .collect(),
            arrows: world
                .query::<(&CanvasArrow, Has<boards::InheritedBoard>)>()
                .iter(world)
                .map(|(a, inherited)| ArrowData {
                    inherited,
                    ..ArrowData::from(a)
                })
                .collect(),
            layout: world.query::<&LayoutSettings>().iter(world).next().cloned(),
            vars: world.query::<&CanvasVars>().iter(world).next().cloned(),
            source: world.resource::<D2SourceState>().code.clone(),
        }
    }

    pub(super) fn restore(&self, world: &mut World) {
        clear_graph(world);
        set_component(world, self.layout);
        set_component(world, self.vars.clone());
        let mut ids = HashMap::new();
        world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
            let mut commands = world.commands();
            for ShapeData { shape, position } in &self.shapes {
                let id = shape.id.clone();
                let e = spawn_draggable_shape(&mut commands, position.truncate(), shape.clone());
                if self.boards.locked(&id) {
                    commands.entity(e).insert(boards::InheritedBoard);
                }
                ids.insert(id, e);
                commands
                    .entity(e)
                    .insert(Transform::from_translation(*position));
            }
            for arrow in &self.arrows {
                spawn_arrow(&mut commands, &assets, &ids, arrow.clone());
            }
        });
        world.insert_resource(self.boards.clone());
        world.flush();
        write_source(world, self.source.clone());
    }
}

pub(super) fn spawn_arrow(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    ids: &HashMap<String, Entity>,
    arrow: ArrowData,
) {
    let nodes = arrow
        .shape_ids
        .into_iter()
        .map(|shape_id| ArrowNode {
            entity: ids[shape_id.as_str()],
            shape_id,
        })
        .collect();
    let entity = arrow::spawn_styled_arrow(
        commands,
        assets,
        CanvasArrow {
            nodes,
            label: arrow.label,
            direction: arrow.direction,
            style: arrow.style,
        },
    );
    if arrow.inherited {
        commands.entity(entity).insert(boards::InheritedBoard);
    }
}
