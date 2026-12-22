use super::*;
use crate::canvas::shape::HeaderColor;
use std::collections::HashMap;

// Entity values in arrows are transient. Rebind each endpoint by its unique
// D2 shape ID whenever a document is restored.
#[derive(PartialEq)]
pub(super) struct Snapshot {
    shapes: Vec<(CanvasShape, Vec3, Color)>,
    arrows: Vec<CanvasArrow>,
    direction: Option<CanvasDirection>,
    vars: Option<CanvasVars>,
    source: String,
}

impl Snapshot {
    pub fn read(world: &mut World) -> Self {
        Self {
            shapes: world
                .query::<(&CanvasShape, &Transform, &HeaderColor)>()
                .iter(world)
                .map(|(s, t, c)| (s.clone(), t.translation, c.0))
                .collect(),
            arrows: world.query::<&CanvasArrow>().iter(world).cloned().collect(),
            direction: world
                .query::<&CanvasDirection>()
                .iter(world)
                .next()
                .cloned(),
            vars: world.query::<&CanvasVars>().iter(world).next().cloned(),
            source: world.resource::<D2SourceState>().code.clone(),
        }
    }
    pub fn restore(self, world: &mut World) {
        clear_graph(world);
        set_component(world, self.direction);
        set_component(world, self.vars);
        let mut ids = HashMap::new();
        world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
            let mut commands = world.commands();
            for (shape, pos, color) in self.shapes {
                let e = spawn_draggable_shape(
                    &mut commands,
                    pos.truncate(),
                    shape.size,
                    color,
                    &shape.id,
                    &shape.label,
                    &shape.kind,
                );
                ids.insert(shape.id.clone(), e);
                commands
                    .entity(e)
                    .insert((shape, Transform::from_translation(pos)));
            }
            for mut arrow in self.arrows {
                for node in &mut arrow.nodes {
                    node.entity = ids[&node.shape_id];
                }
                let e = spawn_canvas_arrow(
                    &mut commands,
                    &assets,
                    arrow.nodes.clone(),
                    arrow.label.clone(),
                );
                commands.entity(e).insert(arrow);
            }
        });
        world.flush();
        write_source(world, self.source);
    }
}
