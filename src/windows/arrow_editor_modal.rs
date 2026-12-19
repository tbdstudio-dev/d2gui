use super::safe_despawn;
use crate::canvas::arrow::{ArrowHeadVisual, ArrowLabelVisual};
use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars, OpenArrowEditorEvent};
use crate::ime_input::{ImeInputBox, ImeInputText, spawn_ime_input};
use crate::ui::UiRootEntity;
use crate::windows::d2_source_code::graph_to_code::rebuild_d2_code;
use crate::windows::d2_source_code::{D2SourceCodeTextArea, D2SourceState};
use crate::windows::shape_editor_modal::ShapeEditorWindow;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::text::{FontSize, TextLayout};
use bevy::window::PrimaryWindow;
use vut::{ButtonShape, HasModifier, SubWindow, SubWindowClosed, UiButton, VutEnvironment, Widget};

#[derive(Component)]
pub struct ArrowEditorWindow {
    pub arrow_entity: Entity,
}

#[derive(Component)]
pub struct ArrowLabelInput;

pub struct ArrowEditorPlugin;

impl Plugin for ArrowEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_open_arrow_editor)
            .add_systems(PreUpdate, block_enter_when_arrow_editor_open)
            .add_systems(
                Update,
                (on_subwindow_closed_arrow, cleanup_hidden_arrow_window),
            )
            .add_systems(PostUpdate, enforce_single_line_arrow_label);
    }
}

fn block_enter_when_arrow_editor_open(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    win_q: Query<(), With<ArrowEditorWindow>>,
) {
    if !win_q.is_empty() {
        keys.clear_just_pressed(KeyCode::Enter);
        keys.clear_just_pressed(KeyCode::NumpadEnter);
        keys.release(KeyCode::Enter);
        keys.release(KeyCode::NumpadEnter);
    }
}

fn enforce_single_line_arrow_label(
    mut q: Query<(Entity, &mut ImeInputBox), With<ArrowLabelInput>>,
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

fn on_subwindow_closed_arrow(
    mut reader: MessageReader<SubWindowClosed>,
    mut commands: Commands,
    q: Query<Entity, With<ArrowEditorWindow>>,
) {
    for msg in reader.read() {
        if q.contains(msg.window) {
            safe_despawn(&mut commands, msg.window);
        }
    }
}

fn cleanup_hidden_arrow_window(
    mut commands: Commands,
    q: Query<(Entity, &Node, &InheritedVisibility), With<ArrowEditorWindow>>,
) {
    for (e, node, vis) in &q {
        if node.display == Display::None || !vis.get() {
            safe_despawn(&mut commands, e);
        }
    }
}
fn on_open_arrow_editor(
    trigger: On<OpenArrowEditorEvent>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    existing_arrow_q: Query<Entity, With<ArrowEditorWindow>>,
    existing_shape_q: Query<Entity, With<ShapeEditorWindow>>,
    arrow_q: Query<&CanvasArrow>,
) {
    for e in &existing_arrow_q {
        safe_despawn(&mut commands, e);
    }
    for e in &existing_shape_q {
        safe_despawn(&mut commands, e);
    }

    let arrow_entity = trigger.0;
    let Ok(arrow) = arrow_q.get(arrow_entity) else {
        return;
    };

    let chain_text = arrow
        .nodes
        .iter()
        .map(|n| n.shape_id.as_str())
        .collect::<Vec<_>>()
        .join("  →  ");
    let (win_w, win_h) = (360.0, 236.0);
    let (left_px, top_px) = window_q
        .single()
        .map(|w| {
            (
                ((w.width() - win_w) * 0.5).max(40.0),
                ((w.height() - win_h) * 0.5).max(40.0),
            )
        })
        .unwrap_or((460.0, 220.0));

    let current_label = arrow
        .label
        .clone()
        .unwrap_or_default()
        .replace(['\n', '\r'], "");
    let env = VutEnvironment::default();

    commands.entity(ui_root.0).with_children(|root| {
        let win = SubWindow::new("Edit Arrow", ui_root.0)
            .left(left_px)
            .top(top_px)
            .width(win_w)
            .height(win_h)
            .resizable(false)
            .spawn(root, &env);

        root.commands().entity(win).insert((
            ArrowEditorWindow { arrow_entity },
            ZIndex(100),
            GlobalZIndex(100),
        ));
        root.commands().queue(move |world: &mut World| {
            if world.get_entity(win).is_err() {
                return;
            }
            if let Some(mut node) = world.get_mut::<Node>(win) {
                (node.width, node.height, node.min_height, node.max_height) = (
                    Val::Px(win_w),
                    Val::Px(win_h),
                    Val::Px(win_h),
                    Val::Px(win_h),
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
            if let Some(mut bnode) = world.get_mut::<Node>(body_ent) {
                (bnode.height, bnode.max_height, bnode.flex_grow) =
                    (Val::Px(win_h - 36.0), Val::Px(win_h - 36.0), 0.0);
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
                    .with_children(|badge| {
                        badge.spawn((
                            Text::new(chain_text),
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
                    .with_children(|field| {
                        field.spawn((
                            Text::new("Label"),
                            TextFont {
                                font_size: FontSize::Px(12.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.72, 0.76, 0.84)),
                        ));
                        let input_entity = spawn_ime_input(field, current_label);
                        field
                            .commands()
                            .entity(input_entity)
                            .insert(ArrowLabelInput);
                        field.commands().queue(move |w: &mut World| {
                            if w.get_entity(input_entity).is_err() {
                                return;
                            }
                            if let Some(mut n) = w.get_mut::<Node>(input_entity) {
                                (n.height, n.min_height, n.max_height, n.overflow) = (
                                    Val::Px(38.0),
                                    Val::Px(38.0),
                                    Val::Px(38.0),
                                    Overflow::clip(),
                                );
                            }
                        });
                    });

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
                        actions.commands().entity(del_btn).observe(on_delete_arrow);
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
                                right
                                    .commands()
                                    .entity(cancel_btn)
                                    .observe(on_cancel_editor);
                                let save_btn = UiButton::solid("Save")
                                    .shape(ButtonShape::Pill)
                                    .spawn(right, &env);
                                right.commands().entity(save_btn).observe(on_save_arrow);
                            });
                    });
                });
            });
        });
    });
}

fn on_cancel_editor(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<Entity, With<ArrowEditorWindow>>,
) {
    for e in &win_q {
        safe_despawn(&mut commands, e);
    }
}

fn on_save_arrow(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<(Entity, &ArrowEditorWindow)>,
    mut inputs: ParamSet<(
        Query<&ImeInputBox, With<ArrowLabelInput>>,
        Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    )>,
    mut arrows: ParamSet<(Query<&mut CanvasArrow>, Query<&CanvasArrow>)>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    mut state: ResMut<D2SourceState>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    let Ok((win_ent, editor)) = win_q.single() else {
        return;
    };
    let trimmed = inputs
        .p0()
        .single()
        .map(|b| b.value.replace(['\n', '\r'], "").trim().to_string())
        .ok();
    if let (Some(val), Ok(mut arrow)) = (trimmed, arrows.p0().get_mut(editor.arrow_entity)) {
        arrow.label = if val.is_empty() { None } else { Some(val) };
    }
    safe_despawn(&mut commands, win_ent);
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &all_shapes,
        &arrows.p1(),
        &mut state,
        &mut inputs.p1(),
        &mut text_q,
        &mut span_q,
    );
}

fn on_delete_arrow(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<(Entity, &ArrowEditorWindow)>,
    head_q: Query<&ArrowHeadVisual>,
    lbl_q: Query<&ArrowLabelVisual>,
    mut arrows: ParamSet<(Query<&mut CanvasArrow>, Query<&CanvasArrow>)>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    let Ok((win_ent, editor)) = win_q.single() else {
        return;
    };
    if let Ok(heads) = head_q.get(editor.arrow_entity) {
        for &h in &heads.0 {
            safe_despawn(&mut commands, h);
        }
    }
    if let Ok(lbl) = lbl_q.get(editor.arrow_entity) {
        safe_despawn(&mut commands, lbl.0);
    }
    if let Ok(mut arrow) = arrows.p0().get_mut(editor.arrow_entity) {
        arrow.nodes.clear();
    }
    safe_despawn(&mut commands, editor.arrow_entity);
    safe_despawn(&mut commands, win_ent);
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &all_shapes,
        &arrows.p1(),
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}
