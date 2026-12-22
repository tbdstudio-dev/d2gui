mod document_io;
use super::arrow::{ArrowHeadAssets, spawn_canvas_arrow};
use super::document::CanvasDocument;
use super::*;
use crate::ime_input::ImeInputBox;
use crate::windows::{
    ActiveModalGuard,
    d2_source_code::{D2SourceCodeTextArea, D2SourceState, graph_to_code::build_d2_source_string},
};
use std::collections::VecDeque;

pub struct ActionPlugin;
impl Plugin for ActionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<History>()
            .init_resource::<DragState>()
            .add_systems(Update, shortcuts);
    }
}

#[derive(Resource, Default)]
pub(super) struct DragState(pub Option<(Entity, Vec2)>);

pub enum CanvasAction {
    AddShape {
        shape: CanvasShape,
        position: Vec2,
        color: Color,
    },
    Connect(Vec<ArrowNode>),
    Move {
        id: String,
        from: Vec2,
        to: Vec2,
    },
    PreviewShape(Entity, CanvasShape),
    PreviewArrow(Entity, CanvasArrow),
    Save,
    Cancel,
    DeleteShape(Entity),
    DeleteArrow(Entity),
    Direction(D2Direction),
    Theme(u32),
    Engine(D2LayoutEngine),
    ToggleSketch,
    Import(import::ParsedGraph),
    Undo,
    Redo,
}

enum Entry {
    Document(Box<CanvasDocument>),
    Move { id: String, position: Vec2 },
}

#[derive(Resource, Default)]
pub(crate) struct History {
    undo: VecDeque<Entry>,
    redo: Vec<Entry>,
    preview: Option<Box<CanvasDocument>>,
}
impl History {
    pub fn is_previewing(&self) -> bool {
        self.preview.is_some()
    }
    fn push(&mut self, entry: Entry) {
        if self.undo.len() >= 100 {
            self.undo.pop_front();
        }
        self.undo.push_back(entry);
        self.redo.clear();
    }
}

fn shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    modal: ActiveModalGuard,
    inputs: Query<&ImeInputBox>,
    drag: Res<DragState>,
    mut commands: Commands,
) {
    use KeyCode::*;
    if !keys.any_pressed([ControlLeft, ControlRight, SuperLeft, SuperRight])
        || modal.is_any_open()
        || drag.0.is_some()
        || inputs.iter().any(|b| b.focused)
    {
        return;
    }
    if keys.just_pressed(KeyY)
        || (keys.just_pressed(KeyZ) && keys.any_pressed([ShiftLeft, ShiftRight]))
    {
        commands.queue(CanvasAction::Redo);
    } else if keys.just_pressed(KeyZ) {
        commands.queue(CanvasAction::Undo);
    }
}

fn travel(world: &mut World, h: &mut History, redo: bool) {
    if h.is_previewing() || world.resource::<DragState>().0.is_some() {
        return;
    }
    let Some(entry) = (if redo {
        h.redo.pop()
    } else {
        h.undo.pop_back()
    }) else {
        return;
    };
    let inverse = match entry {
        Entry::Document(document) => {
            let current = CanvasDocument::capture(world);
            document.restore(world);
            Entry::Document(Box::new(current))
        }
        Entry::Move { id, position } => {
            let mut shapes = world.query::<(&CanvasShape, &mut Transform)>();
            let Some((_, mut tf)) = shapes.iter_mut(world).find(|(s, _)| s.id == id) else {
                return;
            };
            let previous = tf.translation.truncate();
            tf.translation = position.extend(tf.translation.z);
            Entry::Move {
                id,
                position: previous,
            }
        }
    };
    if redo {
        h.undo.push_back(inverse);
    } else {
        h.redo.push(inverse);
    }
}

impl Command for CanvasAction {
    type Out = ();
    fn apply(self, world: &mut World) {
        world.resource_scope(|world, mut history: Mut<History>| self.dispatch(world, &mut history));
    }
}
impl CanvasAction {
    fn dispatch(self, world: &mut World, h: &mut History) {
        use CanvasAction::*;
        // A modal preview is one transaction. Do not merge toolbar commands into it.
        if h.is_previewing()
            && !matches!(
                self,
                PreviewShape(..)
                    | PreviewArrow(..)
                    | Save
                    | Cancel
                    | DeleteShape(_)
                    | DeleteArrow(_)
            )
        {
            return;
        }
        match self {
            Undo | Redo => travel(world, h, matches!(self, Redo)),
            Move { id, from, to } => {
                if from == to {
                    return;
                }
                let mut shapes = world.query::<(&CanvasShape, &mut Transform)>();
                if let Some((_, mut tf)) = shapes.iter_mut(world).find(|(s, _)| s.id == id) {
                    tf.translation = to.extend(tf.translation.z);
                    h.push(Entry::Move { id, position: from });
                }
            }
            Cancel => {
                if let Some(old) = h.preview.take() {
                    old.restore(world);
                }
            }
            Save => {
                if let Some(old) = h.preview.take()
                    && *old != CanvasDocument::capture(world)
                {
                    h.push(Entry::Document(old));
                }
            }
            PreviewShape(e, shape) => {
                if world.get::<CanvasShape>(e).is_none_or(|s| s == &shape) {
                    return;
                }
                h.preview
                    .get_or_insert_with(|| Box::new(CanvasDocument::capture(world)));
                let children = world
                    .get::<Children>(e)
                    .map(|c| c.iter().collect::<Vec<_>>())
                    .unwrap_or_default();
                for child in children {
                    if world.get::<shape::ShapeTitleText>(child).is_some()
                        && let Some(mut text) = world.get_mut::<Text2d>(child)
                    {
                        text.0 = shape.label.clone();
                    }
                }
                world.entity_mut(e).insert(shape);
                sync_source(world);
            }
            PreviewArrow(e, arrow) => {
                if world.get::<CanvasArrow>(e).is_none_or(|a| a == &arrow) {
                    return;
                }
                h.preview
                    .get_or_insert_with(|| Box::new(CanvasDocument::capture(world)));
                world.entity_mut(e).insert(arrow);
                sync_source(world);
            }
            action => {
                let before = h
                    .preview
                    .take()
                    .unwrap_or_else(|| Box::new(CanvasDocument::capture(world)));
                if !action.edit(world) {
                    return;
                }
                world.flush();
                sync_source(world);
                if *before != CanvasDocument::capture(world) {
                    h.push(Entry::Document(before));
                }
            }
        }
    }

    fn edit(self, world: &mut World) -> bool {
        use CanvasAction::*;
        match self {
            AddShape {
                shape,
                position,
                color,
            } => {
                if world
                    .query::<&CanvasShape>()
                    .iter(world)
                    .any(|s| s.id == shape.id)
                {
                    return false;
                }
                let mut commands = world.commands();
                let e = spawn_draggable_shape(
                    &mut commands,
                    position,
                    shape.size,
                    color,
                    &shape.id,
                    &shape.label,
                    &shape.kind,
                );
                commands.entity(e).insert(shape);
            }
            Connect(nodes) => {
                if nodes.len() < 2
                    || nodes.iter().any(|n| {
                        world
                            .get::<CanvasShape>(n.entity)
                            .is_none_or(|s| s.id != n.shape_id)
                    })
                {
                    return false;
                }
                world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
                    spawn_canvas_arrow(&mut world.commands(), &assets, nodes, None);
                });
            }
            DeleteShape(e) => {
                if world.get::<CanvasShape>(e).is_none() {
                    return false;
                }
                let mut remove = Vec::new();
                for (id, mut arrow) in world.query::<(Entity, &mut CanvasArrow)>().iter_mut(world) {
                    arrow.nodes.retain(|n| n.entity != e);
                    if arrow.nodes.len() < 2 {
                        remove.push(id);
                    }
                }
                for id in remove {
                    world.despawn(id);
                }
                world.despawn(e);
            }
            DeleteArrow(e) => {
                if world.get::<CanvasArrow>(e).is_none() {
                    return false;
                }
                world.despawn(e);
            }
            Direction(direction) => set_component(world, Some(CanvasDirection { direction })),
            Theme(_) | Engine(_) | ToggleSketch => {
                let mut vars = world
                    .query::<&CanvasVars>()
                    .iter(world)
                    .next()
                    .cloned()
                    .unwrap_or_default();
                match self {
                    Theme(0) => vars.remove_d2_config("theme-id"),
                    Theme(id) => vars.set_d2_config("theme-id", id.to_string()),
                    Engine(engine) => vars.set_d2_config("layout-engine", engine.as_d2()),
                    ToggleSketch if vars.get_d2_config("sketch") == Some("true") => {
                        vars.remove_d2_config("sketch")
                    }
                    ToggleSketch => vars.set_d2_config("sketch", "true"),
                    _ => unreachable!(),
                }
                let empty = vars.d2_config.is_empty() && vars.vars.is_empty();
                set_component(world, (!empty).then_some(vars));
            }
            Import(graph) => {
                clear_graph(world);
                world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
                    import::spawn_import(&mut world.commands(), &assets, graph);
                });
            }
            _ => unreachable!(),
        }
        true
    }
}

fn graph_entities(world: &mut World) -> Vec<Entity> {
    world
        .query_filtered::<Entity, Or<(With<CanvasArrow>, With<CanvasShape>)>>()
        .iter(world)
        .collect()
}
fn clear_graph(world: &mut World) {
    world.resource_mut::<DragState>().0 = None;
    *world.resource_mut::<CanvasToolMode>() = CanvasToolMode::SelectAndDrag;
    for e in graph_entities(world) {
        world.despawn(e);
    }
}
fn set_component<T: Component>(world: &mut World, value: Option<T>) {
    let old = world.query_filtered::<Entity, With<T>>().iter(world).next();
    match (old, value) {
        (Some(e), Some(v)) => {
            world.entity_mut(e).insert(v);
        }
        (None, Some(v)) => {
            world.spawn(v);
        }
        (Some(e), None) => {
            world.despawn(e);
        }
        _ => {}
    }
}
fn sync_source(world: &mut World) {
    let mut dirs = world.query::<&CanvasDirection>();
    let mut vars = world.query::<&CanvasVars>();
    let mut shapes = world.query::<&CanvasShape>();
    let mut arrows = world.query::<&CanvasArrow>();
    let code = build_d2_source_string(
        &dirs.query(world),
        &vars.query(world),
        &shapes.query(world),
        &arrows.query(world),
    );
    write_source(world, code);
}
fn write_source(world: &mut World, code: String) {
    let mut state = world.resource_mut::<D2SourceState>();
    if state.code == code {
        return;
    }
    state.code = code.clone();
    let mut areas = world.query_filtered::<&mut ImeInputBox, With<D2SourceCodeTextArea>>();
    let Ok(mut area) = areas.single_mut(world) else {
        return;
    };
    area.value = code.clone();
    area.blink_timer = 0.;
    area.just_focused = area.focused;
    let (head, tail) = (area.text_entity, area.tail_entity);
    if let Some(mut text) = world.get_mut::<Text>(head) {
        text.0 = code;
    }
    if let Some(mut span) = world.get_mut::<TextSpan>(tail) {
        span.0.clear();
    }
}

#[cfg(test)]
mod tests;
