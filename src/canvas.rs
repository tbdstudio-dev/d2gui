pub mod arrow;
pub mod direction;
pub mod vars;

pub use arrow::{ArrowNode, CanvasArrow, OpenArrowEditorEvent};
pub use direction::{CanvasDirection, D2Direction};
pub use vars::{CanvasVars, D2LayoutEngine, D2Var};

use arrow::{
    ArrowHeadAssets, detect_arrow_click, setup_arrow_assets, spawn_canvas_arrow,
    update_and_draw_canvas_arrows,
};
use bevy::picking::events::{PointerClick, PointerDrag};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use std::fmt;

use crate::windows::shape_editor_modal::ShapeEditorWindow;

#[derive(Event, Debug, Clone, Copy)]
pub struct OpenShapeEditorEvent(pub Entity);

#[derive(Resource, Default, PartialEq, Eq, Debug, Clone)]
pub enum CanvasToolMode {
    #[default]
    SelectAndDrag,
    ConnectArrow(Vec<Entity>),
}

#[derive(Component, Clone, Debug)]
pub struct CanvasShape {
    pub id: String,
    pub label: String,
    pub kind: String,
}

impl fmt::Display for CanvasShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let escaped = self.label.replace('"', "\\\"");
        if self.kind.is_empty() || self.kind == "rectangle" {
            write!(f, "{}: \"{}\"", self.id, escaped)
        } else {
            write!(f, "{}: \"{}\" {{ shape: {} }}", self.id, escaped, self.kind)
        }
    }
}

#[derive(Resource, Default)]
pub struct ShapeSpawnCounter(pub usize);

pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShapeSpawnCounter>()
            .init_resource::<CanvasToolMode>()
            .add_systems(Startup, (setup_arrow_assets, spawn_initial_shapes))
            .add_systems(
                Update,
                (
                    detect_shape_click,
                    detect_arrow_click,
                    finish_arrow_chain_on_esc_or_right_click,
                    update_and_draw_canvas_arrows,
                    draw_selected_shape_highlight,
                ),
            );
    }
}

pub fn spawn_initial_shapes(mut commands: Commands) {
    let presets = [
        (
            (-140.0, 20.0),
            (110.0, 80.0),
            (0.32, 0.62, 0.96),
            "id3",
            "Shape 1",
        ),
        (
            (20.0, -30.0),
            (130.0, 90.0),
            (0.95, 0.48, 0.36),
            "id2",
            "Shape 2",
        ),
        (
            (180.0, 50.0),
            (90.0, 90.0),
            (0.36, 0.80, 0.56),
            "id1",
            "Shape 3",
        ),
    ];
    for ((x, y), (w, h), (r, g, b), id, label) in presets {
        spawn_draggable_shape(
            &mut commands,
            Vec2::new(x, y),
            Vec2::new(w, h),
            Color::srgb(r, g, b),
            id,
            label,
            "rectangle",
        );
    }
}

pub fn spawn_draggable_shape(
    commands: &mut Commands,
    position: Vec2,
    size: Vec2,
    color: Color,
    id: &str,
    label: &str,
    kind: &str,
) -> Entity {
    commands
        .spawn((
            CanvasShape {
                id: id.into(),
                label: label.into(),
                kind: kind.into(),
            },
            Sprite {
                color,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(position.x, position.y, 0.0),
            Pickable::default(),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text2d::new(label),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Transform::from_xyz(0.0, 0.0, 1.0),
                Pickable::IGNORE,
            ));
        })
        .observe(on_shape_drag)
        .observe(on_shape_click_for_connect)
        .id()
}

fn on_shape_drag(
    drag: On<PointerDrag>,
    mode: Res<CanvasToolMode>,
    mut query: Query<&mut Transform>,
) {
    if *mode != CanvasToolMode::SelectAndDrag {
        return;
    }
    if let Ok(mut transform) = query.get_mut(drag.entity) {
        transform.translation.x += drag.delta.x;
        transform.translation.y -= drag.delta.y;
    }
}

fn on_shape_click_for_connect(mut click: On<PointerClick>, mut mode: ResMut<CanvasToolMode>) {
    let CanvasToolMode::ConnectArrow(ref mut entities) = *mode else {
        return;
    };
    if click.button != PointerButton::Primary {
        return;
    }
    click.propagate(false);
    entities.push(click.entity);
}

fn detect_shape_click(
    buttons: Res<ButtonInput<MouseButton>>,
    mode: Res<CanvasToolMode>,
    arrow_win_q: Query<(), With<crate::windows::arrow_editor_modal::ArrowEditorWindow>>,
    shape_win_q: Query<(), With<ShapeEditorWindow>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    shapes: Query<(Entity, &Transform, &Sprite), With<CanvasShape>>,
    mut press_pos: Local<Option<Vec2>>,
    mut commands: Commands,
) {
    if !arrow_win_q.is_empty() || !shape_win_q.is_empty() || *mode != CanvasToolMode::SelectAndDrag
    {
        *press_pos = None;
        return;
    }
    let (Ok(win), Ok((cam, cam_tf))) = (window_q.single(), camera_q.single()) else {
        return;
    };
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
        for (ent, tf, sp) in &shapes {
            let pos = tf.translation.truncate();
            let half = sp.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
            if (cursor.x - pos.x).abs() <= half.x && (cursor.y - pos.y).abs() <= half.y {
                commands.trigger(OpenShapeEditorEvent(ent));
                return;
            }
        }
    }
}

fn draw_selected_shape_highlight(
    mut gizmos: Gizmos,
    editor_q: Query<(&ShapeEditorWindow, Option<&InheritedVisibility>)>,
    shapes: Query<(&Transform, &Sprite), With<CanvasShape>>,
) {
    let Ok((editor, vis)) = editor_q.single() else {
        return;
    };
    if vis.is_some_and(|v| !v.get()) {
        return;
    }
    let Ok((tf, sp)) = shapes.get(editor.shape_entity) else {
        return;
    };
    let pos = tf.translation.truncate();
    let sz = sp.custom_size.unwrap_or(Vec2::new(100.0, 80.0));
    gizmos.rect_2d(pos, sz + Vec2::splat(8.0), Color::srgb(1.0, 0.80, 0.20));
    gizmos.rect_2d(
        pos,
        sz + Vec2::splat(14.0),
        Color::srgba(1.0, 0.80, 0.20, 0.45),
    );
}

fn finish_arrow_chain_on_esc_or_right_click(
    mut commands: Commands,
    mut mode: ResMut<CanvasToolMode>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    shape_q: Query<&CanvasShape>,
    arrow_assets: Res<ArrowHeadAssets>,
) {
    let CanvasToolMode::ConnectArrow(ref entities) = *mode else {
        return;
    };
    if keys.just_pressed(KeyCode::Escape) || mouse_buttons.just_pressed(MouseButton::Right) {
        let nodes: Vec<ArrowNode> = entities
            .iter()
            .filter_map(|&entity| {
                shape_q.get(entity).ok().map(|shape| ArrowNode {
                    entity,
                    shape_id: shape.id.clone(),
                })
            })
            .collect();
        if nodes.len() >= 2 {
            spawn_canvas_arrow(&mut commands, &arrow_assets, nodes, None);
        }
        *mode = CanvasToolMode::SelectAndDrag;
    }
}
