use bevy::picking::events::{PointerClick, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use std::fmt;
mod basic;
mod class;
mod sql_table;
mod style;
mod text;
use super::{
    CanvasToolMode,
    action::boards::{Boards, InheritedBoard},
};
use crate::windows::ActiveModalGuard;
use crate::windows::shape_editor_modal::ShapeEditorWindow;
pub use basic::{BASIC_KINDS, BasicShape, BasicShapeKind};
pub use class::{ClassField, ClassMember, ClassMethod, UmlClass};
pub use sql_table::{SqlColumn, SqlTable};
use std::sync::atomic::{AtomicU32, Ordering};
use style::ShapeStyle;
pub use text::{TextFormat, TextShape, TextStyle};

pub const DEFAULT_SHAPE_SIZE: Vec2 = Vec2::new(130.0, 90.0);

// Keep simple D2 identifiers and signatures readable. Quote array types,
// qualified names and punctuation that D2 would interpret as syntax.
fn scalar(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || "_ (),+".contains(c))
    {
        value.to_owned()
    } else {
        serde_json::to_string(value).expect("string serialization")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeKind {
    Basic(BasicShape),
    Class(UmlClass),
    SqlTable(SqlTable),
    Text(TextShape),
}
impl Default for ShapeKind {
    fn default() -> Self {
        Self::Basic(default())
    }
}
impl ShapeKind {
    pub fn from_d2(key: &str) -> Self {
        match key {
            "text" => Self::Text(default()),
            "class" => Self::Class(default()),
            "sql-table" | "sql_table" => Self::SqlTable(default()),
            _ => Self::Basic(BasicShape {
                kind: BasicShapeKind::from_d2(key),
                ..default()
            }),
        }
    }
    pub fn title(&self) -> Option<&'static str> {
        match self {
            Self::Text(_) => Some("Text"),
            Self::Basic(_) => None,
            Self::Class(_) => Some("UML Class"),
            Self::SqlTable(_) => Some("SQL Table"),
        }
    }
}
pub fn kind_label(key: &str) -> &str {
    ShapeKind::from_d2(key).title().unwrap_or(key)
}
static SPAWN_Z_STEP: AtomicU32 = AtomicU32::new(10);

fn next_spawn_z() -> f32 {
    SPAWN_Z_STEP.fetch_add(1, Ordering::Relaxed) as f32 * 10.0
}

#[derive(Event, Debug, Clone, Copy)]
pub struct OpenShapeEditorEvent(pub Entity);

use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};

#[derive(Resource, Default)]
pub(super) struct ShapeIndex(std::collections::HashMap<String, Entity>);

fn index_shape(mut world: DeferredWorld, context: HookContext) {
    let id = world.get::<CanvasShape>(context.entity).unwrap().id.clone();
    if let Some(mut index) = world.get_resource_mut::<ShapeIndex>() {
        index.0.insert(id, context.entity);
    }
}

fn unindex_shape(mut world: DeferredWorld, context: HookContext) {
    let id = world.get::<CanvasShape>(context.entity).unwrap().id.clone();
    if let Some(mut index) = world.get_resource_mut::<ShapeIndex>() {
        index.0.remove(&id);
    }
}

pub(super) fn lookup(world: &mut World, id: &str) -> Option<Entity> {
    // Standalone command worlds can be created without the canvas plugin.
    if !world.contains_resource::<ShapeIndex>() {
        let ids = world
            .query::<(Entity, &CanvasShape)>()
            .iter(world)
            .map(|(e, s)| (s.id.clone(), e))
            .collect();
        world.insert_resource(ShapeIndex(ids));
    }
    world.resource::<ShapeIndex>().0.get(id).copied()
}

#[derive(Component, Clone, Debug, PartialEq)]
#[component(on_add = index_shape, on_remove = unindex_shape)]
pub struct CanvasShape {
    pub id: String,
    pub label: String,
    pub parent_id: Option<String>,
    pub kind: ShapeKind,
    pub dimensions: Dimensions,
    pub font: LabelFont,
    pub size: Vec2,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelFont {
    pub size: Option<u8>,
    pub color: Option<String>,
}

impl LabelFont {
    fn fields(&self) -> Vec<String> {
        let mut fields = Vec::new();
        if let Some(size) = self.size {
            fields.push(format!("style.font-size: {size}"));
        }
        if let Some(color) = &self.color {
            fields.push(format!("style.font-color: {color:?}"));
        }
        fields
    }

    fn write_fields(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for field in self.fields() {
            writeln!(f, "  {field}")?;
        }
        Ok(())
    }
}

/// Optional D2 output dimensions, independent of the canvas card size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dimensions {
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl Dimensions {
    pub fn equal_sides(kind: &ShapeKind) -> bool {
        matches!(kind, ShapeKind::Basic(b) if matches!(b.kind, BasicShapeKind::Circle | BasicShapeKind::Square))
    }

    fn fields(self) -> impl Iterator<Item = String> {
        [("width", self.width), ("height", self.height)]
            .into_iter()
            .filter_map(|(key, v)| v.map(|n| format!("{key}: {n}")))
    }

    fn write_fields(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for field in self.fields() {
            writeln!(f, "  {field}")?;
        }
        Ok(())
    }
}

#[derive(Component)]
pub struct ShapeTitleText;

#[derive(Component)]
pub(super) struct ShapeHeader;

pub(super) fn sync_board_colors(
    mut commands: Commands,
    boards: Res<Boards>,
    shapes: Query<&CanvasShape>,
    mut headers: Query<(
        &ChildOf,
        &mut MeshMaterial2d<ColorMaterial>,
        Ref<ShapeHeader>,
    )>,
    assets: Res<ShapeAssets>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut colors: Local<std::collections::HashMap<usize, Handle<ColorMaterial>>>,
) {
    for (parent, mut material, header) in &mut headers {
        if !boards.is_changed() && !header.is_added() {
            continue;
        }
        let Ok(shape) = shapes.get(parent.parent()) else {
            continue;
        };
        let index = boards.shape_board(&shape.id);
        let dimmed = boards.locked(&shape.id);
        if header.is_added() && dimmed {
            // One translucent cover dims the header, body, border and both labels together.
            commands.spawn((
                ChildOf(parent.parent()),
                Sprite::from_color(
                    Color::srgba(0.08, 0.09, 0.12, 0.55),
                    shape.size + Vec2::splat(3.),
                ),
                Transform::from_xyz(0., 0., 0.5),
                Pickable::IGNORE,
            ));
        }

        let handle = if index == 0 {
            &assets.header_mat
        } else {
            colors
                .entry(index)
                .or_insert_with(|| materials.add(ColorMaterial::from_color(Boards::color(index))))
        };
        if material.0 != *handle {
            material.0 = handle.clone();
        }
    }
}

#[derive(Resource, Clone)]
pub struct ShapeAssets {
    pub unit_rect: Handle<Mesh>,
    pub header_mat: Handle<ColorMaterial>,
    pub body_mat: Handle<ColorMaterial>,
    pub border_mat: Handle<ColorMaterial>,
}

pub fn setup_shape_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.insert_resource(ShapeAssets {
        unit_rect: meshes.add(Rectangle::new(1.0, 1.0)),
        header_mat: materials.add(ColorMaterial::from_color(Boards::color(0))),
        body_mat: materials.add(ColorMaterial::from_color(Color::srgb(0.14, 0.17, 0.23))),
        border_mat: materials.add(ColorMaterial::from_color(Color::srgb(0.32, 0.38, 0.48))),
    });
}

impl CanvasShape {
    pub fn new(id: String, label: String, kind: ShapeKind) -> Self {
        let size = if kind.title().is_some() {
            STRUCTURED_SIZE
        } else {
            DEFAULT_SHAPE_SIZE
        };
        Self {
            id,
            label,
            parent_id: None,
            kind,
            dimensions: default(),
            font: default(),
            size,
        }
    }

    pub fn is_container(&self) -> bool {
        matches!(self.kind, ShapeKind::Basic(_)) && self.size != DEFAULT_SHAPE_SIZE
    }
    fn header_text(&self) -> String {
        match &self.kind {
            ShapeKind::Text(t) => format!("{} · {}", t.format.label(), self.id),
            _ => self.label.clone(),
        }
    }
    fn body_text(&self) -> String {
        if self.is_container() {
            return String::new();
        }
        fn summarize(
            title: &str,
            id: &str,
            items: impl ExactSizeIterator<Item = String>,
        ) -> Vec<String> {
            let count = items.len();
            let mut lines = vec![format!("{title}  /  {id}")];
            lines.extend(items.take(4));
            if count > 4 {
                lines.push(format!("+ {} more", count - 4));
            }
            lines
        }
        let title = self.kind.title().unwrap_or("Shape");
        let lines = match &self.kind {
            ShapeKind::Text(_) => self.label.lines().take(5).map(str::to_owned).collect(),
            ShapeKind::Basic(_) => return format!("+ id: {}", self.id),
            ShapeKind::Class(c) => {
                summarize(title, &self.id, c.members.iter().map(ClassMember::summary))
            }
            ShapeKind::SqlTable(t) => {
                summarize(title, &self.id, t.columns.iter().map(SqlColumn::summary))
            }
        };
        lines
            .into_iter()
            .map(|l| {
                let mut width = 0;
                for (index, c) in l.char_indices() {
                    width += if c.is_ascii() { 1 } else { 2 };
                    if width > 36 {
                        return format!("{}...", &l[..index]);
                    }
                }
                l
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
pub const STRUCTURED_SIZE: Vec2 = Vec2::new(254., 142.);
#[derive(Component)]
struct ShapeBodyText;

impl fmt::Display for CanvasShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let escaped = self.label.replace('"', "\\\"");

        match &self.kind {
            ShapeKind::Text(t) => {
                return t.write_d2(f, &self.id, &self.label, self.dimensions, &self.font);
            }
            ShapeKind::Basic(b) => {
                return b.write_d2(f, &self.id, &escaped, self.dimensions, &self.font);
            }
            ShapeKind::Class(c) => {
                writeln!(f, "{}: \"{}\" {{", self.id, escaped)?;
                writeln!(f, "  shape: class")?;
                self.dimensions.write_fields(f)?;
                self.font.write_fields(f)?;
                for member in &c.members {
                    writeln!(f, "  {member}")?;
                }
            }
            ShapeKind::SqlTable(t) => {
                writeln!(f, "{}: \"{}\" {{", self.id, escaped)?;
                writeln!(f, "  shape: sql-table")?;
                self.dimensions.write_fields(f)?;
                self.font.write_fields(f)?;
                for column in &t.columns {
                    writeln!(f, "  {column}")?;
                }
            }
        }
        write!(f, "}}")
    }
}
#[derive(Resource, Default)]
pub struct ShapeSpawnCounter(pub usize);

fn bring_shape_to_front(
    target: Option<Entity>,
    shapes: &mut Query<(Entity, &mut Transform), With<CanvasShape>>,
) {
    if target.is_some_and(|e| shapes.get(e).is_ok_and(|(_, t)| t.translation.z < 0.)) {
        return;
    }
    let mut list: Vec<(Entity, f32)> = shapes
        .iter()
        .filter(|(e, tf)| tf.translation.z >= 0. && Some(*e) != target)
        .map(|(e, tf)| (e, tf.translation.z))
        .collect();
    list.sort_by(|a, b| a.1.total_cmp(&b.1));

    for (idx, (ent, _)) in list.iter().enumerate() {
        if let Ok((_, mut tf)) = shapes.get_mut(*ent) {
            tf.translation.z = (idx + 1) as f32 * 10.0;
        }
    }
    if let Some(top_ent) = target {
        let top_z = (list.len() + 1) as f32 * 10.0;
        if let Ok((_, mut tf)) = shapes.get_mut(top_ent) {
            tf.translation.z = top_z;
        }
    }
}

pub fn spawn_draggable_shape(
    commands: &mut Commands,
    position: Vec2,
    shape: CanvasShape,
) -> Entity {
    let size = shape.size;
    let ent = commands
        .spawn((
            shape,
            Sprite {
                color: Color::NONE,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(position.x, position.y, next_spawn_z()),
            Pickable::default(),
        ))
        .observe(on_shape_drag_start)
        .observe(on_shape_drag)
        .observe(on_shape_drag_end)
        .observe(on_shape_click_for_connect)
        .id();

    commands.queue(move |world: &mut World| spawn_visuals(world, ent));
    ent
}

pub(super) fn refresh_shape(world: &mut World, ent: Entity, shape: CanvasShape) {
    let resized = world
        .get::<CanvasShape>(ent)
        .is_some_and(|old| old.size != shape.size);
    let children = world
        .get::<Children>(ent)
        .map(|c| c.iter().collect::<Vec<_>>())
        .unwrap_or_default();
    if resized {
        if let Some(mut sprite) = world.get_mut::<Sprite>(ent) {
            sprite.custom_size = Some(shape.size);
        }
        world.entity_mut(ent).insert(shape);
        // Keep Children attached while replacing visuals. Removing the last
        // child first can reorder shapes in the ECS query used for D2 output.
        spawn_visuals(world, ent);
        world.flush();
        for child in children {
            world.despawn(child);
        }
    } else {
        for child in children {
            let text = if world.get::<ShapeTitleText>(child).is_some() {
                shape.header_text()
            } else if world.get::<ShapeBodyText>(child).is_some() {
                shape.body_text()
            } else {
                continue;
            };
            if let Some(mut t) = world.get_mut::<Text2d>(child) {
                t.0 = text;
            }
        }
        world.entity_mut(ent).insert(shape);
    }
}

fn spawn_visuals(world: &mut World, ent: Entity) {
    let Some(shape) = world.get::<CanvasShape>(ent) else {
        return;
    };
    let size = shape.size;
    let header_h = 24.0_f32.min(size.y * 0.4);
    let border_thickness = 1.5;
    let label_str = shape.header_text();
    let body = shape.body_text();
    let ShapeAssets {
        unit_rect,
        body_mat,
        border_mat,
        header_mat,
    } = world.resource::<ShapeAssets>().clone();

    let header_y = (size.y - header_h) * 0.5;
    let divider_y = size.y * 0.5 - header_h;
    let body_top_y = divider_y - 8.0;
    let body_left_x = -size.x * 0.5 + 10.0;

    world.commands().entity(ent).with_children(|parent| {
        parent.spawn((
            Mesh2d(unit_rect.clone()),
            MeshMaterial2d(border_mat.clone()),
            Transform::from_xyz(0.0, 0.0, -0.1).with_scale(Vec3::new(
                size.x + border_thickness * 2.0,
                size.y + border_thickness * 2.0,
                1.0,
            )),
            Pickable::IGNORE,
        ));

        parent.spawn((
            Mesh2d(unit_rect.clone()),
            MeshMaterial2d(body_mat),
            Transform::from_xyz(0.0, 0.0, 0.0).with_scale(size.extend(1.0)),
            Pickable::IGNORE,
        ));

        parent.spawn((
            Mesh2d(unit_rect.clone()),
            ShapeHeader,
            MeshMaterial2d(header_mat),
            Transform::from_xyz(0.0, header_y, 0.1).with_scale(Vec3::new(size.x, header_h, 1.0)),
            Pickable::IGNORE,
        ));

        parent.spawn((
            Mesh2d(unit_rect),
            MeshMaterial2d(border_mat),
            Transform::from_xyz(0.0, divider_y, 0.2).with_scale(Vec3::new(size.x, 1.5, 1.0)),
            Pickable::IGNORE,
        ));

        parent.spawn((
            ShapeTitleText,
            Text2d::new(label_str),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(Color::WHITE),
            Transform::from_xyz(0.0, header_y, 0.3),
            Pickable::IGNORE,
        ));

        parent.spawn((
            ShapeBodyText,
            Text2d::new(body),
            TextFont {
                font_size: FontSize::Px(12.0),
                ..default()
            },
            TextColor(Color::srgb(0.78, 0.84, 0.92)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(body_left_x, body_top_y, 0.3),
            Pickable::IGNORE,
        ));
    });
}
fn on_shape_drag_start(
    drag_start: On<PointerDragStart>,
    locked: Query<(), With<InheritedBoard>>,
    mut drag_state: ResMut<super::action::DragState>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    mut shapes: Query<(Entity, &mut Transform), With<CanvasShape>>,
) {
    if modal_guard.is_any_open() || *mode != CanvasToolMode::SelectAndDrag {
        return;
    }
    if locked.contains(drag_start.entity) {
        return;
    }
    if let Ok((_, tf)) = shapes.get(drag_start.entity) {
        drag_state.0 = Some((drag_start.entity, tf.translation.truncate()));
    }
    bring_shape_to_front(Some(drag_start.entity), &mut shapes);
}

fn on_shape_drag_end(
    end: On<PointerDragEnd>,
    mut state: ResMut<super::action::DragState>,
    mut commands: Commands,
) {
    if let Some((e, from)) = state.0
        && e == end.entity
    {
        state.0 = None;
        // Resolve the final position after the last queued group translation.
        commands.queue(move |world: &mut World| {
            if let (Some(shape), Some(tf)) =
                (world.get::<CanvasShape>(e), world.get::<Transform>(e))
            {
                super::action::CanvasAction::Move {
                    id: shape.id.clone(),
                    from,
                    to: tf.translation.truncate(),
                }
                .apply(world);
            }
        });
    }
}
fn on_shape_drag(
    drag: On<PointerDrag>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    query: Query<&CanvasShape, Without<InheritedBoard>>,
    mut commands: Commands,
) {
    if modal_guard.is_any_open() || *mode != CanvasToolMode::SelectAndDrag {
        return;
    }
    if let Ok(s) = query.get(drag.entity) {
        let id = s.id.clone();
        let delta = Vec2::new(drag.delta.x, -drag.delta.y);
        commands.queue(move |world: &mut World| {
            super::container::translate(world, &id, delta);
            super::container::fit_branch(world, &id, &mut std::collections::HashSet::new());
        });
    }
}

fn on_shape_click_for_connect(
    mut click: On<PointerClick>,
    nodes: Query<&CanvasShape>,
    root: Query<&super::LayoutSettings>,
    mut mode: ResMut<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    mut shapes: Query<(Entity, &mut Transform), With<CanvasShape>>,
) {
    if modal_guard.is_any_open() {
        return;
    }
    let CanvasToolMode::ConnectArrow(ref mut entities) = *mode else {
        return;
    };
    if click.button != PointerButton::Primary {
        return;
    }
    click.propagate(false);
    if let Some(&last) = entities.last()
        && let (Ok(from), Ok(to)) = (nodes.get(last), nodes.get(click.entity))
        && super::grid::GridRules::new(root.single().copied().unwrap_or_default(), nodes.iter())
            .forbidden(&from.id, &to.id)
    {
        return;
    }
    bring_shape_to_front(Some(click.entity), &mut shapes);
    entities.push(click.entity);
}

pub(super) fn detect_shape_click(
    hover: Res<super::arrow::CanvasHover>,
    buttons: Res<ButtonInput<MouseButton>>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    window_q: Query<&Window, With<PrimaryWindow>>,
    mut shapes: Query<(Entity, &mut Transform), With<CanvasShape>>,
    mut press: Local<Option<(Entity, Vec2, bool)>>,
    mut commands: Commands,
) {
    if modal_guard.is_any_open() || matches!(*mode, CanvasToolMode::ConnectArrow(_)) {
        *press = None;
        return;
    }
    let cursor = window_q.single().ok().and_then(Window::cursor_position);
    let deleting = *mode == CanvasToolMode::Delete;
    let target = if deleting {
        hover.shape.or(hover.arrow)
    } else {
        hover.shape
    };
    if buttons.just_pressed(MouseButton::Left) {
        *press = target.zip(cursor).map(|(e, p)| (e, p, deleting));
    }
    if buttons.just_released(MouseButton::Left)
        && let Some((entity, start, was_deleting)) = press.take()
        && deleting == was_deleting
        && target == Some(entity)
        && cursor.is_some_and(|p| p.distance(start) <= 5.)
    {
        use super::action::CanvasAction;
        if !deleting {
            bring_shape_to_front(Some(entity), &mut shapes);
            commands.trigger(OpenShapeEditorEvent(entity));
        } else if hover.shape.is_some() {
            commands.queue(CanvasAction::DeleteShape(entity));
        } else if hover.overlapping.is_empty() {
            commands.queue(CanvasAction::DeleteArrow(entity));
        } else {
            commands.trigger(super::arrow::ChooseArrowEvent(hover.overlapping.clone()));
        }
    }
}

pub(super) fn draw_selected_shape_highlight(
    mut gizmos: Gizmos,
    editor_q: Query<(&ShapeEditorWindow, Option<&InheritedVisibility>)>,
    shapes: Query<(&Transform, &CanvasShape)>,
) {
    let Ok((editor, vis)) = editor_q.single() else {
        return;
    };
    if vis.is_some_and(|v| !v.get()) {
        return;
    }
    let Ok((tf, sh)) = shapes.get(editor.shape_entity) else {
        return;
    };
    let pos = tf.translation.truncate();
    let sz = sh.size;
    gizmos.rect_2d(pos, sz + Vec2::splat(8.0), Color::srgb(1.0, 0.80, 0.20));
    gizmos.rect_2d(
        pos,
        sz + Vec2::splat(14.0),
        Color::srgba(1.0, 0.80, 0.20, 0.45),
    );
}
