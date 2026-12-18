pub mod arrow;
pub mod direction;
pub mod vars;

pub use arrow::{ArrowNode, CanvasArrow};
pub use direction::{CanvasDirection, D2Direction};
pub use vars::{CanvasVars, D2LayoutEngine};

use arrow::{
    ArrowHeadAssets, setup_arrow_assets, spawn_canvas_arrow, update_and_draw_canvas_arrows,
};
use bevy::picking::events::{PointerClick, PointerDrag};
use bevy::prelude::*;
use bevy::text::FontSize;
use std::fmt;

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
        let escaped_label = self.label.replace('"', "\\\"");
        if self.kind.is_empty() || self.kind == "rectangle" {
            write!(f, "{}: \"{}\"", self.id, escaped_label)
        } else {
            write!(
                f,
                "{}: \"{}\" {{ shape: {} }}",
                self.id, escaped_label, self.kind
            )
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
                    finish_arrow_chain_on_esc_or_right_click,
                    update_and_draw_canvas_arrows,
                ),
            );
    }
}

pub fn spawn_initial_shapes(mut commands: Commands) {
    spawn_draggable_shape(
        &mut commands,
        Vec2::new(-140.0, 20.0),
        Vec2::new(110.0, 80.0),
        Color::srgb(0.32, 0.62, 0.96),
        "id3",
        "Shape 1",
        "rectangle",
    );
    spawn_draggable_shape(
        &mut commands,
        Vec2::new(20.0, -30.0),
        Vec2::new(130.0, 90.0),
        Color::srgb(0.95, 0.48, 0.36),
        "id2",
        "Shape 2",
        "rectangle",
    );
    spawn_draggable_shape(
        &mut commands,
        Vec2::new(180.0, 50.0),
        Vec2::new(90.0, 90.0),
        Color::srgb(0.36, 0.80, 0.56),
        "id1",
        "Shape 3",
        "rectangle",
    );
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

    // 避免連續重複加入同一個形狀
    if entities.last() != Some(&click.entity) {
        entities.push(click.entity);
    }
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
