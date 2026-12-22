use super::*;
use crate::canvas::shape::HeaderColor;
use std::collections::HashMap;

use crate::canvas::document::{ArrowData, ShapeData};

impl CanvasDocument {
    pub(in crate::canvas) fn capture(world: &mut World) -> Self {
        Self {
            shapes: world
                .query::<(&CanvasShape, &Transform, &HeaderColor)>()
                .iter(world)
                .map(|(s, t, c)| ShapeData {
                    shape: s.clone(),
                    position: t.translation,
                    header_color: c.0,
                })
                .collect(),
            arrows: world
                .query::<&CanvasArrow>()
                .iter(world)
                .map(ArrowData::from)
                .collect(),
            direction: world
                .query::<&CanvasDirection>()
                .iter(world)
                .next()
                .cloned(),
            vars: world.query::<&CanvasVars>().iter(world).next().cloned(),
            source: world.resource::<D2SourceState>().code.clone(),
        }
    }

    pub(super) fn restore(self, world: &mut World) {
        clear_graph(world);
        set_component(world, self.direction);
        set_component(world, self.vars);
        let mut ids = HashMap::new();
        world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
            let mut commands = world.commands();
            for ShapeData {
                shape,
                position,
                header_color,
            } in self.shapes
            {
                let e = spawn_draggable_shape(
                    &mut commands,
                    position.truncate(),
                    shape.size,
                    header_color,
                    &shape.id,
                    &shape.label,
                    &shape.kind,
                );
                ids.insert(shape.id.clone(), e);
                commands
                    .entity(e)
                    .insert((shape, Transform::from_translation(position)));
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
                arrow::spawn_styled_arrow(
                    &mut commands,
                    &assets,
                    CanvasArrow {
                        nodes,
                        label: arrow.label,
                        direction: arrow.direction,
                        style: arrow.style,
                    },
                );
            }
        });
        world.flush();
        write_source(world, self.source);
    }
}
