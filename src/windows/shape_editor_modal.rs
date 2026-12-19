pub mod actions;

use super::safe_despawn;
use crate::canvas::{CanvasShape, OpenShapeEditorEvent};
use crate::ime_input::{ImeInputBox, spawn_ime_input};
use crate::ui::UiRootEntity;
use crate::windows::arrow_editor_modal::ArrowEditorWindow;
use actions::{on_cancel_shape, on_delete_shape, on_save_shape};
use bevy::prelude::*;
use bevy::text::{FontSize, TextLayout};
use bevy::window::PrimaryWindow;
use vut::{ButtonShape, HasModifier, SubWindow, SubWindowClosed, UiButton, VutEnvironment, Widget};

pub const D2_SHAPE_KINDS: &[&str] = &[
    "rectangle",
    "circle",
    "diamond",
    "oval",
    "hexagon",
    "cylinder",
    "cloud",
    "person",
    "package",
    "queue",
    "step",
];

#[derive(Component)]
pub struct ShapeEditorWindow {
    pub shape_entity: Entity,
}
#[derive(Component)]
pub struct ShapeLabelInput;
#[derive(Component)]
pub struct ShapeKindState(pub usize);
#[derive(Component)]
pub struct ShapeKindTriggerText;
#[derive(Component)]
pub struct ShapeKindMenu;
#[derive(Component)]
pub struct ShapeKindOption(pub usize);

pub struct ShapeEditorPlugin;

impl Plugin for ShapeEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_open_shape_editor)
            .add_systems(PreUpdate, block_enter_when_shape_editor_open)
            .add_systems(
                Update,
                (on_subwindow_closed_shape, cleanup_hidden_shape_window),
            )
            .add_systems(PostUpdate, enforce_single_line_shape_label);
    }
}

fn block_enter_when_shape_editor_open(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    win_q: Query<(), With<ShapeEditorWindow>>,
) {
    if !win_q.is_empty() {
        keys.clear_just_pressed(KeyCode::Enter);
        keys.clear_just_pressed(KeyCode::NumpadEnter);
        keys.release(KeyCode::Enter);
        keys.release(KeyCode::NumpadEnter);
    }
}

fn enforce_single_line_shape_label(
    mut q: Query<(Entity, &mut ImeInputBox), With<ShapeLabelInput>>,
    children_q: Query<&Children>,
    mut text_q: Query<&mut Text>,
    mut span_q: Query<&mut TextSpan>,
) {
    for (root_ent, mut box_val) in &mut q {
        if box_val.value.contains(['\n', '\r']) {
            box_val.value = box_val.value.replace(['\n', '\r'], "");
        }
        let mut stack = vec![root_ent];
        while let Some(curr) = stack.pop() {
            if let Ok(mut t) = text_q.get_mut(curr) {
                if t.0.contains(['\n', '\r']) {
                    t.0 = t.0.replace(['\n', '\r'], "");
                }
            }
            if let Ok(mut s) = span_q.get_mut(curr) {
                if s.0.contains(['\n', '\r']) {
                    s.0 = s.0.replace(['\n', '\r'], "");
                }
            }
            if let Ok(kids) = children_q.get(curr) {
                stack.extend(kids.iter());
            }
        }
    }
}

fn on_subwindow_closed_shape(
    mut reader: MessageReader<SubWindowClosed>,
    mut commands: Commands,
    q: Query<Entity, With<ShapeEditorWindow>>,
) {
    for msg in reader.read() {
        if q.contains(msg.window) {
            safe_despawn(&mut commands, msg.window);
        }
    }
}

fn cleanup_hidden_shape_window(
    mut commands: Commands,
    q: Query<(Entity, &Node, &InheritedVisibility), With<ShapeEditorWindow>>,
) {
    for (e, node, vis) in &q {
        if node.display == Display::None || !vis.get() {
            safe_despawn(&mut commands, e);
        }
    }
}
fn on_open_shape_editor(
    trigger: On<OpenShapeEditorEvent>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    existing_shape_q: Query<Entity, With<ShapeEditorWindow>>,
    existing_arrow_q: Query<Entity, With<ArrowEditorWindow>>,
    shape_q: Query<&CanvasShape>,
) {
    for e in &existing_shape_q {
        safe_despawn(&mut commands, e);
    }
    for e in &existing_arrow_q {
        safe_despawn(&mut commands, e);
    }
    let Ok(shape) = shape_q.get(trigger.0) else {
        return;
    };

    let (win_w, win_h) = (360.0, 304.0);
    let (left_px, top_px) = window_q
        .single()
        .map(|w| {
            (
                ((w.width() - win_w) * 0.5).max(40.0),
                ((w.height() - win_h) * 0.5).max(40.0),
            )
        })
        .unwrap_or((460.0, 200.0));

    let header_badge = format!("ID: {}", shape.id);
    let current_label = shape.label.replace(['\n', '\r'], "");
    let raw_kind = if shape.kind.is_empty() {
        "rectangle"
    } else {
        shape.kind.as_str()
    };
    let selected_idx = D2_SHAPE_KINDS
        .iter()
        .position(|&k| k == raw_kind)
        .unwrap_or(0);
    let env = VutEnvironment::default();

    commands.entity(ui_root.0).with_children(|root| {
        let win = SubWindow::new("Edit Shape", ui_root.0)
            .left(left_px)
            .top(top_px)
            .width(win_w)
            .height(win_h)
            .resizable(false)
            .spawn(root, &env);
        root.commands().entity(win).insert((
            ShapeEditorWindow {
                shape_entity: trigger.0,
            },
            ShapeKindState(selected_idx),
            ZIndex(100),
            GlobalZIndex(100),
        ));
        root.commands().queue(move |world: &mut World| {
            if world.get_entity(win).is_err() {
                return;
            }
            if let Some(mut n) = world.get_mut::<Node>(win) {
                (n.width, n.height, n.min_height, n.max_height, n.overflow) = (
                    Val::Px(win_w),
                    Val::Px(win_h),
                    Val::Px(win_h),
                    Val::Px(win_h),
                    Overflow::visible(),
                );
            }
            let Some(body_ent) = world
                .get::<Children>(win)
                .and_then(|c| c.get(1).copied().or_else(|| c.last().copied()))
            else {
                return;
            };
            if world.get_entity(body_ent).is_err() {
                return;
            }
            if let Some(mut bn) = world.get_mut::<Node>(body_ent) {
                (bn.height, bn.max_height, bn.flex_grow, bn.overflow) = (
                    Val::Px(win_h - 36.0),
                    Val::Px(win_h - 36.0),
                    0.0,
                    Overflow::visible(),
                );
            }
            world.commands().entity(body_ent).with_children(|body| {
                body.spawn(Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|wrap| {
                    wrap.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.18, 0.25, 0.36, 0.55)),
                        BorderColor::all(Color::srgba(0.35, 0.65, 1.0, 0.35)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(header_badge),
                            TextFont {
                                font_size: FontSize::Px(13.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.55, 0.84, 1.0)),
                            TextLayout::no_wrap(),
                        ));
                    });
                    wrap.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(|f| {
                        f.spawn((
                            Text::new("Label"),
                            TextFont {
                                font_size: FontSize::Px(12.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.72, 0.76, 0.84)),
                        ));
                        let ent = spawn_ime_input(f, current_label);
                        f.commands().entity(ent).insert(ShapeLabelInput);
                        f.commands().queue(move |w: &mut World| {
                            if w.get_entity(ent).is_err() {
                                return;
                            }
                            if let Some(mut n) = w.get_mut::<Node>(ent) {
                                (n.height, n.min_height, n.max_height, n.overflow) = (
                                    Val::Px(38.0),
                                    Val::Px(38.0),
                                    Val::Px(38.0),
                                    Overflow::clip(),
                                );
                            }
                        });
                    });
                    actions::spawn_shape_dropdown(wrap, selected_idx);
                    wrap.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(1.0),
                            margin: UiRect::top(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)),
                    ));
                    wrap.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|actions| {
                        let del_btn = UiButton::ghost("Delete")
                            .shape(ButtonShape::Pill)
                            .spawn(actions, &env);
                        actions.commands().entity(del_btn).observe(on_delete_shape);
                        actions
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|right| {
                                let cancel_btn = UiButton::ghost("Cancel")
                                    .shape(ButtonShape::Pill)
                                    .spawn(right, &env);
                                right.commands().entity(cancel_btn).observe(on_cancel_shape);
                                let save_btn = UiButton::solid("Save")
                                    .shape(ButtonShape::Pill)
                                    .spawn(right, &env);
                                right.commands().entity(save_btn).observe(on_save_shape);
                            });
                    });
                });
            });
        });
    });
}
