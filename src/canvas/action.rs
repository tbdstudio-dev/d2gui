pub mod boards;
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
        app.init_resource::<boards::Boards>()
            .init_resource::<History>()
            .init_resource::<DragState>()
            .add_systems(Update, shortcuts);
    }
}

#[derive(Resource, Default)]
pub(super) struct DragState(pub Option<(Entity, Vec2)>);

pub enum CanvasAction {
    Board(boards::Edit),
    AddShape { shape: CanvasShape, position: Vec2 },
    Connect(Vec<ArrowNode>),
    Move { id: String, from: Vec2, to: Vec2 },
    SetParent(Entity, Option<String>),
    PreviewShape(Entity, CanvasShape),
    PreviewArrow(Entity, CanvasArrow),
    Save,
    Cancel,
    DeleteShape(Entity),
    DeleteArrow(Entity),
    Layout(LayoutSettings),
    Variable(vars::VariableEdit),
    Theme(u32),
    Engine(Option<D2LayoutEngine>),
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
            let Some(previous) = container::move_to(world, &id, position) else {
                return;
            };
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
                SetParent(..)
                    | PreviewShape(..)
                    | PreviewArrow(..)
                    | Save
                    | Cancel
                    | DeleteShape(_)
                    | DeleteArrow(_)
            )
        {
            return;
        }
        let locked = match &self {
            SetParent(_, Some(parent))
                if world
                    .get_resource::<boards::Boards>()
                    .is_some_and(|b| b.locked(parent)) =>
            {
                true
            }
            Move { id, .. } => world
                .get_resource::<boards::Boards>()
                .is_some_and(|b| b.locked(id)),
            PreviewShape(e, _)
            | PreviewArrow(e, _)
            | DeleteShape(e)
            | DeleteArrow(e)
            | SetParent(e, _) => world.get::<boards::InheritedStep>(*e).is_some(),
            _ => false,
        };
        if locked {
            return;
        }
        // Never regenerate the document from a stale board after a manual source edit.
        if !matches!(self, Import(_) | Undo | Redo | Cancel | Save | Move { .. })
            && let Some(b) = world.get_resource::<boards::Boards>()
            && b.kind.is_some()
            && b.source() != world.resource::<D2SourceState>().code
        {
            world.insert_resource(grid::GridWarning(
                "Import the edited D2 source before editing boards".into(),
                4.,
            ));
            return;
        }
        if matches!(self, DeleteShape(_) | DeleteArrow(_)) && boards::inherited_delete(world, &self)
        {
            if let Some(old) = h.preview.take() {
                old.restore(world);
            }
            world.insert_resource(grid::GridWarning(
                "Delete inherited items on the board where they were created".into(),
                4.,
            ));
            return;
        }
        if let Some(message) = grid::rejection(world, &self) {
            world.insert_resource(grid::GridWarning(message, 4.));
            return;
        }
        match self {
            Board(edit) => boards::apply(world, h, edit),
            Variable(edit) => {
                let before = CanvasDocument::capture(world);
                let old = before.vars.clone().unwrap_or_default();
                let Ok(next) = edit.updated(&old, &before.source) else {
                    return;
                };
                if old == next {
                    return;
                }
                let Ok(code) = variable_source(&before.source, &old, &next) else {
                    return;
                };
                h.push(Entry::Document(Box::new(before)));
                set_component(world, (!next.is_empty()).then_some(next));
                if world
                    .get_resource::<boards::Boards>()
                    .is_some_and(|b| b.kind.is_some())
                {
                    sync_source(world)
                } else {
                    write_source(world, code);
                }
            }
            Undo | Redo => travel(world, h, matches!(self, Redo)),
            Move { id, from, to } => {
                if from == to {
                    return;
                }
                if world
                    .get_resource::<boards::Boards>()
                    .is_some_and(|b| b.kind.is_some())
                {
                    if container::move_to(world, &id, from).is_some() {
                        h.push(Entry::Document(Box::new(CanvasDocument::capture(world))));
                        container::move_to(world, &id, to);
                    }
                } else if container::move_to(world, &id, to).is_some() {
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
            SetParent(e, parent) => {
                let old = h
                    .preview
                    .is_none()
                    .then(|| Box::new(CanvasDocument::capture(world)));
                if container::reparent(world, e, parent) {
                    if let Some(old) = old {
                        h.preview = Some(old);
                    }
                    sync_source(world);
                }
            }
            PreviewShape(e, shape) => {
                if world.get::<CanvasShape>(e).is_some_and(|s| {
                    s.parent_id != shape.parent_id
                        || (s.is_container() && !matches!(shape.kind, shape::ShapeKind::Basic(_)))
                }) {
                    return;
                }

                if world.get::<CanvasShape>(e).is_none_or(|s| s == &shape) {
                    return;
                }
                h.preview
                    .get_or_insert_with(|| Box::new(CanvasDocument::capture(world)));
                shape::refresh_shape(world, e, shape);
                container::fit(world);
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
                let root_config = before.boards.active != 0
                    && matches!(action, Theme(_) | Engine(_) | ToggleSketch);
                if !action.edit(world) {
                    return;
                }
                world.flush();
                container::fit(world);
                if root_config {
                    let config = world
                        .query::<&CanvasVars>()
                        .iter(world)
                        .next()
                        .map(|vars| vars.d2_config.clone())
                        .unwrap_or_default();
                    let mut boards = world.resource_mut::<boards::Boards>();
                    boards.set_render_config(config);
                    let code = boards.source();
                    write_source(world, code);
                } else {
                    sync_source(world);
                }
                if *before != CanvasDocument::capture(world) {
                    h.push(Entry::Document(before));
                }
            }
        }
    }

    fn edit(self, world: &mut World) -> bool {
        use CanvasAction::*;
        match self {
            AddShape { shape, position } => {
                if world
                    .query::<&CanvasShape>()
                    .iter(world)
                    .any(|s| s.id == shape.id)
                    || world
                        .query::<&future::FutureShape>()
                        .iter(world)
                        .any(|s| s.shape.id == shape.id)
                {
                    return false;
                }
                let mut commands = world.commands();
                spawn_draggable_shape(&mut commands, position, shape);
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
                for (id, arrow) in world.query::<(Entity, &CanvasArrow)>().iter(world) {
                    if arrow.nodes.iter().any(|node| node.entity == e) {
                        remove.push(id);
                    }
                }
                for id in remove {
                    world.despawn(id);
                }
                container::delete_and_promote(world, e);
            }
            DeleteArrow(e) => {
                if world.get::<CanvasArrow>(e).is_none() {
                    return false;
                }
                world.despawn(e);
            }
            Layout(settings) => set_component(world, settings.explicit()),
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
                    Engine(None) => vars.remove_d2_config("layout-engine"),
                    Engine(Some(engine)) => vars.set_d2_config("layout-engine", engine.as_d2()),
                    ToggleSketch if vars.get_d2_config("sketch") == Some("true") => {
                        vars.remove_d2_config("sketch")
                    }
                    ToggleSketch => vars.set_d2_config("sketch", "true"),
                    _ => unreachable!(),
                }
                let empty = vars.is_empty();
                set_component(world, (!empty).then_some(vars));
            }
            Import(mut graph) => {
                world.insert_resource(graph.boards.take().unwrap_or_default());
                set_component::<LayoutSettings>(world, None);
                set_component::<CanvasVars>(world, None);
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
// Preserve the rest of the source, including comments and hand-written D2.
pub(crate) fn variable_source(
    source: &str,
    old: &CanvasVars,
    next: &CanvasVars,
) -> Result<String, &'static str> {
    let block = next.to_string();
    if old.is_empty() {
        return Ok(if source.is_empty() {
            block
        } else {
            format!("{block}\n{source}")
        });
    }
    let previous = old.to_string();
    let Some((left, right)) = source.split_once(&previous) else {
        return Err("Edit custom vars in Source");
    };
    let right = if block.is_empty() {
        right.strip_prefix('\n').unwrap_or(right)
    } else {
        right
    };
    Ok(format!("{left}{block}{right}"))
}

fn sync_source(world: &mut World) {
    let mut dirs = world.query::<&LayoutSettings>();
    let mut vars = world.query::<&CanvasVars>().iter(world).next().cloned();
    if world
        .get_resource::<boards::Boards>()
        .is_some_and(|b| b.active != 0)
        && let Some(vars) = &mut vars
    {
        vars.d2_config.clear();
    }
    let mut shapes = world.query::<&CanvasShape>();
    let mut arrows = world.query::<&CanvasArrow>();
    let code = build_d2_source_string(
        dirs.iter(world),
        vars.iter().filter(|v| !v.is_empty()),
        shapes.iter(world),
        arrows.iter(world),
    );
    let code = boards::compose(world, code);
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
    area.cursor_byte = code.len();
    area.selection_anchor = None;
    let entity = area.text_entity;
    if let Some(mut text) = world.get_mut::<Text>(entity) {
        text.0 = code;
    }
}

#[cfg(test)]
mod tests;
