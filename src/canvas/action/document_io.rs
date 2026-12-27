use super::*;
use std::collections::HashMap;

use crate::canvas::document::{ArrowData, ShapeData};

impl CanvasDocument {
    pub(in crate::canvas) fn capture(world: &mut World) -> Self {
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
                .query::<(&CanvasArrow, Has<boards::InheritedStep>)>()
                .iter(world)
                .map(|(a, inherited_step)| ArrowData {
                    inherited_step,
                    ..ArrowData::from(a)
                })
                .collect(),
            layout: world.query::<&LayoutSettings>().iter(world).next().cloned(),
            vars: world.query::<&CanvasVars>().iter(world).next().cloned(),
            source: world.resource::<D2SourceState>().code.clone(),
        }
    }

    pub(super) fn restore(self, world: &mut World) {
        clear_graph(world);
        set_component(world, self.layout);
        set_component(world, self.vars);
        let mut ids = HashMap::new();
        world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
            let mut commands = world.commands();
            for ShapeData { shape, position } in self.shapes {
                let id = shape.id.clone();
                let e = spawn_draggable_shape(&mut commands, position.truncate(), shape);
                if self.boards.locked(&id) {
                    commands.entity(e).insert(boards::InheritedStep);
                }
                ids.insert(id, e);
                commands
                    .entity(e)
                    .insert(Transform::from_translation(position));
            }
            for arrow in self.arrows {
                let nodes = arrow
                    .shape_ids
                    .into_iter()
                    .map(|shape_id| ArrowNode {
                        entity: ids[&shape_id],
                        shape_id,
                    })
                    .collect();
                let entity = arrow::spawn_styled_arrow(
                    &mut commands,
                    &assets,
                    CanvasArrow {
                        nodes,
                        label: arrow.label,
                        direction: arrow.direction,
                        style: arrow.style,
                    },
                );
                if arrow.inherited_step {
                    commands.entity(entity).insert(boards::InheritedStep);
                }
            }
        });
        world.insert_resource(self.boards);
        world.flush();
        write_source(world, self.source);
    }
}
