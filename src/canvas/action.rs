pub mod boards;
mod document_io;
mod history;
use super::arrow::{ArrowHeadAssets, spawn_canvas_arrow};
use super::document::CanvasDocument;
use super::*;
use crate::ime_input::ImeInputBox;
use crate::windows::d2_source_code::{
    D2SourceCodeTextArea, D2SourceState, graph_to_code::build_d2_source_string,
};
pub(crate) use history::History;

pub struct ActionPlugin;
impl Plugin for ActionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<boards::Boards>()
            .init_resource::<shape::ShapeIndex>()
            .init_resource::<History>()
            .init_resource::<DragState>()
            .init_resource::<PendingSource>()
            .add_systems(PostUpdate, flush_preview_source)
            .add_observer(on_history_keyboard);
    }
}

#[derive(Resource, Default)]
pub(crate) struct DragState(pub Option<(Entity, Vec2)>);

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

pub(super) fn on_history_keyboard(ev: On<crate::keyboard::Keyboard>, mut commands: Commands) {
    match *ev.event() {
        crate::keyboard::Keyboard::Undo => commands.queue(CanvasAction::Undo),
        crate::keyboard::Keyboard::Redo => commands.queue(CanvasAction::Redo),
        _ => {}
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
            | SetParent(e, _) => world.get::<boards::InheritedBoard>(*e).is_some(),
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
        if let Some(message) = grid::rejection(world, &self) {
            world.insert_resource(grid::GridWarning(message, 4.));
            return;
        }
        match self {
            Board(edit) => boards::apply(world, h, edit),
            Variable(edit) => {
                let old = world
                    .query::<&CanvasVars>()
                    .iter(world)
                    .next()
                    .cloned()
                    .unwrap_or_default();
                let source = &world.resource::<D2SourceState>().code;
                let Ok(next) = edit.updated(&old, source) else {
                    return;
                };
                if old == next {
                    return;
                }
                let Ok(code) = variable_source(source, &old, &next) else {
                    return;
                };
                h.prepare_edit(world);
                set_component(world, (!next.is_empty()).then_some(next));
                if world
                    .get_resource::<boards::Boards>()
                    .is_some_and(|b| b.kind.is_some())
                {
                    sync_source(world)
                } else {
                    write_source(world, code);
                }
                h.commit_settings(world, false);
            }
            Undo | Redo => h.travel(world, matches!(self, Redo)),
            Move { id, from, to } => {
                if from == to {
                    return;
                }
                h.move_shape(world, &id, from, to);
            }
            Cancel => {
                if let Some(mut pending) = world.get_resource_mut::<PendingSource>() {
                    pending.0 = false;
                }
                h.finish_preview(world, false);
            }
            Save => {
                flush_preview_source(world);
                h.finish_preview(world, true);
            }
            SetParent(e, parent) => {
                h.prepare_edit(world);
                if container::reparent(world, e, parent, &mut h.affected) {
                    h.begin_shape_preview();
                    schedule_preview_source(world);
                }
            }
            PreviewShape(e, shape) => {
                let Some(old) = world.get::<CanvasShape>(e) else {
                    return;
                };
                if old == &shape
                    || old.id != shape.id
                    || old.parent_id != shape.parent_id
                    || (old.is_container() && !matches!(shape.kind, shape::ShapeKind::Basic(_)))
                {
                    return;
                }
                let resize = old.size != shape.size
                    || std::mem::discriminant(&old.kind) != std::mem::discriminant(&shape.kind);
                h.prepare_edit(world);
                h.begin_shape_preview();
                let id = shape.id.clone();
                h.affected.insert(id.clone());
                shape::refresh_shape(world, e, shape);
                if resize {
                    container::fit_branch(world, &id, &mut h.affected);
                }
                schedule_preview_source(world);
            }
            PreviewArrow(e, arrow) => {
                if world.get::<CanvasArrow>(e).is_none_or(|a| a == &arrow) {
                    return;
                }
                h.prepare_edit(world);
                h.track_arrow(world, e);
                world.entity_mut(e).insert(arrow);
                schedule_preview_source(world);
            }
            Connect(nodes) => {
                if nodes.len() < 2
                    || nodes.iter().any(|n| {
                        world
                            .get::<CanvasShape>(n.entity)
                            .is_none_or(|s| s.id != n.shape_id)
                    })
                {
                    return;
                }
                h.prepare_edit(world);
                let e = world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
                    spawn_canvas_arrow(&mut world.commands(), &assets, nodes, None)
                });
                world.flush();
                h.track_new_arrow(e);
                sync_source(world);
                h.commit_graph(world, history::ShapeEdit::Update);
            }
            DeleteArrow(e) => {
                if world.get::<CanvasArrow>(e).is_none() {
                    return;
                }
                h.prepare_edit(world);
                h.track_arrow(world, e);
                world.despawn(e);
                sync_source(world);
                h.commit_graph(world, history::ShapeEdit::Update);
            }
            AddShape { shape, position } => {
                let id = shape.id.clone();
                h.prepare_edit(world);
                if !(AddShape { shape, position }).edit(world) {
                    return;
                }
                world.flush();
                container::fit_branch(world, &id, &mut h.affected);
                sync_source(world);
                h.commit_graph(world, history::ShapeEdit::Add(id));
            }
            DeleteShape(e) => {
                let Some(shape) = world.get::<CanvasShape>(e) else {
                    return;
                };
                let id = shape.id.clone();
                h.prepare_edit(world);
                remove_connections(world, e);
                container::delete_and_promote(world, e, &mut h.affected);
                world.flush();
                sync_source(world);
                h.commit_graph(world, history::ShapeEdit::Delete(id));
            }
            action @ Import(_) => {
                h.prepare_edit(world);
                action.edit(world);
                world.flush();
                container::fit(world);
                sync_source(world);
                h.record_after(CanvasDocument::capture(world));
            }
            action @ (Layout(_) | Theme(_) | Engine(_) | ToggleSketch) => {
                h.prepare_edit(world);
                let root_config = world
                    .get_resource::<boards::Boards>()
                    .is_some_and(|b| b.active != 0)
                    && matches!(action, Theme(_) | Engine(_) | ToggleSketch);
                action.edit(world);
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
                h.commit_settings(world, root_config);
            }
        }
    }

    fn edit(self, world: &mut World) -> bool {
        use CanvasAction::*;
        match self {
            AddShape { shape, position } => {
                if shape::lookup(world, &shape.id).is_some()
                    || world
                        .get_resource::<boards::Boards>()
                        .is_some_and(|b| b.conflicts_with_descendant(&shape.id))
                {
                    return false;
                }
                let mut commands = world.commands();
                spawn_draggable_shape(&mut commands, position, shape);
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
                    Theme(0) => {
                        vars.remove_d2_config("theme");
                        vars.remove_d2_config("theme-id");
                    }
                    Theme(id) => {
                        vars.remove_d2_config("theme-id");
                        vars.set_d2_config("theme", id.to_string());
                    }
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

fn remove_connections(world: &mut World, entity: Entity) {
    let remove: Vec<_> = world
        .query::<(Entity, &CanvasArrow)>()
        .iter(world)
        .filter(|(_, a)| a.nodes.iter().any(|n| n.entity == entity))
        .map(|(e, _)| e)
        .collect();
    for e in remove {
        world.despawn(e);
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

#[derive(Resource, Default)]
struct PendingSource(bool);

fn schedule_preview_source(world: &mut World) {
    if let Some(mut pending) = world.get_resource_mut::<PendingSource>() {
        pending.0 = true;
    } else {
        // Standalone worlds have no PostUpdate schedule.
        sync_source(world);
    }
}

fn flush_preview_source(world: &mut World) {
    if world.get_resource::<PendingSource>().is_some_and(|p| p.0) {
        sync_source(world);
    }
}

fn sync_source(world: &mut World) {
    if let Some(mut pending) = world.get_resource_mut::<PendingSource>() {
        pending.0 = false;
    }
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
