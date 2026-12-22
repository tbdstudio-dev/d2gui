use bevy::picking::events::{PointerClick, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use std::fmt;
mod member;
mod style;
use super::CanvasToolMode;
use crate::ui::dropdown::{DropdownPortal, is_cursor_over_dropdown};
use crate::windows::ActiveModalGuard;
use crate::windows::shape_editor_modal::ShapeEditorWindow;
pub use member::{Member, structured_kind};
use std::sync::atomic::{AtomicU32, Ordering};
use style::ShapeStyle;

pub const DEFAULT_SHAPE_SIZE: Vec2 = Vec2::new(130.0, 90.0);

pub const SHAPE_KINDS: &[&str] = &[
    "rectangle",
    "sql-table",
    "class",
    "square",
    "circle",
    "oval",
    "diamond",
    "hexagon",
    "cylinder",
    "queue",
    "package",
    "step",
    "callout",
    "stored_data",
    "person",
    "cloud",
    "page",
    "document",
    "image",
];

static SPAWN_Z_STEP: AtomicU32 = AtomicU32::new(10);

fn next_spawn_z() -> f32 {
    SPAWN_Z_STEP.fetch_add(1, Ordering::Relaxed) as f32 * 10.0
}

#[derive(Event, Debug, Clone, Copy)]
pub struct OpenShapeEditorEvent(pub Entity);

#[derive(Component, Clone, Debug, PartialEq)]
pub struct CanvasShape {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub size: Vec2,
    pub icon: Option<String>,
    pub style: ShapeStyle,
    pub members: Vec<Member>,
}

#[derive(Component)]
pub struct ShapeTitleText;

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
        header_mat: materials.add(ColorMaterial::from_color(Color::srgb(0.28, 0.56, 0.90))),
        body_mat: materials.add(ColorMaterial::from_color(Color::srgb(0.14, 0.17, 0.23))),
        border_mat: materials.add(ColorMaterial::from_color(Color::srgb(0.32, 0.38, 0.48))),
    });
}

impl CanvasShape {
    pub fn new(id: String, label: String, kind: String) -> Self {
        let size = if structured_kind(&kind).is_some() {
            STRUCTURED_SIZE
        } else {
            DEFAULT_SHAPE_SIZE
        };
        Self {
            id,
            label,
            kind,
            size,
            icon: None,
            style: default(),
            members: vec![],
        }
    }

    fn body_text(&self) -> String {
        let Some(title) = structured_kind(&self.kind) else {
            return format!("+ id: {}", self.id);
        };
        let mut lines = vec![format!("{title}  /  {}", self.id)];
        for m in self.members.iter().take(4) {
            lines.push(m.summary());
        }
        if self.members.len() > 4 {
            lines.push(format!("+ {} more", self.members.len() - 4));
        }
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
        if structured_kind(&self.kind).is_some() {
            let kind = if self.kind == "class" {
                "class"
            } else {
                "sql-table"
            };
            writeln!(f, "{}: \"{}\" {{", self.id, escaped)?;
            writeln!(f, "  shape: {kind}")?;
            for member in &self.members {
                writeln!(f, "  {member}")?;
            }
            self.style.write_d2_fields(f, "  ")?;
            return write!(f, "}}");
        }
        let has_custom_kind = !self.kind.is_empty() && self.kind != "rectangle";
        let has_icon = self.icon.as_deref().is_some_and(|s| !s.trim().is_empty());
        let has_style = !self.style.is_empty();

        if !has_custom_kind && !has_icon && !has_style {
            return write!(f, "{}: \"{}\"", self.id, escaped);
        }

        if has_custom_kind && !has_icon && !has_style {
            return write!(f, "{}: \"{}\" {{ shape: {} }}", self.id, escaped, self.kind);
        }

        writeln!(f, "{}: \"{}\" {{", self.id, escaped)?;
        if has_custom_kind {
            writeln!(f, "  shape: {}", self.kind)?;
        }
        if let Some(ref icon_url) = self.icon {
            let trimmed = icon_url.trim();
            if !trimmed.is_empty() {
                writeln!(f, "  icon: {:?}", trimmed)?;
            }
        }
        self.style.write_d2_fields(f, "  ")?;
        write!(f, "}}")
    }
}

#[derive(Resource, Default)]
pub struct ShapeSpawnCounter(pub usize);

fn bring_shape_to_front(
    target: Option<Entity>,
    shapes: &mut Query<(Entity, &mut Transform), With<CanvasShape>>,
) {
    let mut list: Vec<(Entity, f32)> = shapes
        .iter()
        .filter(|(e, _)| Some(*e) != target)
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
        for child in children {
            world.despawn(child);
        }
        if let Some(mut sprite) = world.get_mut::<Sprite>(ent) {
            sprite.custom_size = Some(shape.size);
        }
        world.entity_mut(ent).insert(shape);
        spawn_visuals(world, ent);
    } else {
        for child in children {
            let text = if world.get::<ShapeTitleText>(child).is_some() {
                shape.label.clone()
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
    let label_str = shape.label.clone();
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
    mut drag_state: ResMut<super::action::DragState>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    mut shapes: Query<(Entity, &mut Transform), With<CanvasShape>>,
) {
    if modal_guard.is_any_open() || *mode != CanvasToolMode::SelectAndDrag {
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
    shapes: Query<(&CanvasShape, &Transform)>,
) {
    if let Some((e, from)) = state.0
        && e == end.entity
    {
        state.0 = None;
        if let Ok((shape, tf)) = shapes.get(e) {
            commands.queue(super::action::CanvasAction::Move {
                id: shape.id.clone(),
                from,
                to: tf.translation.truncate(),
            });
        }
    }
}
fn on_shape_drag(
    drag: On<PointerDrag>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    mut query: Query<&mut Transform, With<CanvasShape>>,
) {
    if modal_guard.is_any_open() || *mode != CanvasToolMode::SelectAndDrag {
        return;
    }
    if let Ok(mut transform) = query.get_mut(drag.entity) {
        transform.translation.x += drag.delta.x;
        transform.translation.y -= drag.delta.y;
    }
}

fn on_shape_click_for_connect(
    mut click: On<PointerClick>,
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
    bring_shape_to_front(Some(click.entity), &mut shapes);
    entities.push(click.entity);
}

pub(super) fn detect_shape_click(
    buttons: Res<ButtonInput<MouseButton>>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    dropdown_q: Query<(&Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    mut shapes: Query<(Entity, &mut Transform, &CanvasShape)>,
    mut press_pos: Local<Option<Vec2>>,
    mut commands: Commands,
) {
    if modal_guard.is_any_open() || *mode != CanvasToolMode::SelectAndDrag {
        *press_pos = None;
        return;
    }
    let (Ok(win), Ok((cam, cam_tf))) = (window_q.single(), camera_q.single()) else {
        return;
    };
    if is_cursor_over_dropdown(win, &dropdown_q) {
        *press_pos = None;
        return;
    }
    let Some(cursor_screen) = win.cursor_position() else {
        return;
    };
    if buttons.just_pressed(MouseButton::Left) {
        *press_pos = Some(cursor_screen);
    }
    if buttons.just_released(MouseButton::Left) {
        let Some(start) = press_pos.take() else {
            return;
        };
        if start.distance(cursor_screen) > 5.0 {
            return;
        }
        let Ok(cursor) = cam.viewport_to_world_2d(cam_tf, cursor_screen) else {
            return;
        };
        let mut sorted: Vec<(Entity, f32, Vec2, Vec2)> = shapes
            .iter()
            .map(|(ent, tf, sh)| {
                (
                    ent,
                    tf.translation.z,
                    tf.translation.truncate(),
                    sh.size * 0.5,
                )
            })
            .collect();
        sorted.sort_by(|a, b| b.1.total_cmp(&a.1));

        for (ent, _, pos, half) in sorted {
            if (cursor.x - pos.x).abs() <= half.x && (cursor.y - pos.y).abs() <= half.y {
                let mut z_query =
                    shapes.transmute_lens_filtered::<(Entity, &mut Transform), With<CanvasShape>>();
                bring_shape_to_front(Some(ent), &mut z_query.query());
                commands.trigger(OpenShapeEditorEvent(ent));
                return;
            }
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
