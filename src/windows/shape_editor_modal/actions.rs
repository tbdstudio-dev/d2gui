use bevy::picking::events::{PointerClick, PointerEnter, PointerLeave};
use bevy::prelude::*;
use bevy::text::FontSize;

use super::{
    D2_SHAPE_KINDS, ShapeEditorWindow, ShapeKindMenu, ShapeKindOption, ShapeKindState,
    ShapeKindTriggerText, ShapeLabelInput,
};
use crate::canvas::arrow::{ArrowHeadVisual, ArrowLabelVisual};
use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars};
use crate::ime_input::{ImeInputBox, ImeInputText};
use crate::windows::d2_source_code::graph_to_code::rebuild_d2_code;
use crate::windows::d2_source_code::{D2SourceCodeTextArea, D2SourceState};

const SELECTED_BG: Color = Color::srgba(0.24, 0.45, 0.78, 0.45);
const HOVER_BG: Color = Color::srgba(1.0, 1.0, 1.0, 0.10);

pub fn spawn_shape_dropdown(parent: &mut ChildSpawnerCommands, selected_idx: usize) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(5.0),
            ..default()
        })
        .with_children(|f| {
            f.spawn((
                Text::new("Shape"),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::srgb(0.72, 0.76, 0.84)),
            ));
            f.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(38.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(0.0)),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.14, 0.16, 0.21)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                Pickable::default(),
            ))
            .with_children(|trig| {
                trig.spawn((
                    ShapeKindTriggerText,
                    Text::new(D2_SHAPE_KINDS[selected_idx]),
                    TextFont {
                        font_size: FontSize::Px(13.5),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Pickable::IGNORE,
                ));
                trig.spawn((
                    Text::new("v"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.65, 0.70, 0.80)),
                    Pickable::IGNORE,
                ));
                trig.spawn((
                    ShapeKindMenu,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(40.0),
                        width: Val::Percent(100.0),
                        max_height: Val::Px(190.0),
                        padding: UiRect::vertical(Val::Px(4.0)),
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        display: Display::None,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.12, 0.14, 0.19)),
                    BorderColor::all(Color::srgba(0.35, 0.65, 1.0, 0.35)),
                    ZIndex(200),
                    GlobalZIndex(200),
                ))
                .with_children(|menu| {
                    for (idx, &kind) in D2_SHAPE_KINDS.iter().enumerate() {
                        let bg = if idx == selected_idx {
                            SELECTED_BG
                        } else {
                            Color::NONE
                        };
                        menu.spawn((
                            ShapeKindOption(idx),
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                                ..default()
                            },
                            BackgroundColor(bg),
                            Pickable::default(),
                        ))
                        .with_children(|item| {
                            item.spawn((
                                Text::new(kind),
                                TextFont {
                                    font_size: FontSize::Px(13.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                                Pickable::IGNORE,
                            ));
                        })
                        .observe(on_option_hover)
                        .observe(on_option_unhover)
                        .observe(on_select_shape_kind);
                    }
                });
            })
            .observe(on_toggle_shape_menu);
        });
}

fn on_option_hover(
    hover: On<PointerEnter>,
    opt_q: Query<&ShapeKindOption>,
    state_q: Query<&ShapeKindState, With<ShapeEditorWindow>>,
    mut bg_q: Query<&mut BackgroundColor>,
) {
    let Ok(opt) = opt_q.get(hover.entity) else {
        return;
    };
    let selected = state_q.single().map(|s| s.0).unwrap_or(usize::MAX);
    if opt.0 != selected {
        if let Ok(mut bg) = bg_q.get_mut(hover.entity) {
            bg.0 = HOVER_BG;
        }
    }
}

fn on_option_unhover(
    unhover: On<PointerLeave>,
    opt_q: Query<&ShapeKindOption>,
    state_q: Query<&ShapeKindState, With<ShapeEditorWindow>>,
    mut bg_q: Query<&mut BackgroundColor>,
) {
    let Ok(opt) = opt_q.get(unhover.entity) else {
        return;
    };
    let selected = state_q.single().map(|s| s.0).unwrap_or(usize::MAX);
    if let Ok(mut bg) = bg_q.get_mut(unhover.entity) {
        bg.0 = if opt.0 == selected {
            SELECTED_BG
        } else {
            Color::NONE
        };
    }
}

pub fn on_toggle_shape_menu(
    mut click: On<PointerClick>,
    mut menu_q: Query<&mut Node, With<ShapeKindMenu>>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    click.propagate(false);
    if let Ok(mut node) = menu_q.single_mut() {
        node.display = if node.display == Display::None {
            Display::Flex
        } else {
            Display::None
        };
    }
}

pub fn on_select_shape_kind(
    mut click: On<PointerClick>,
    opt_q: Query<&ShapeKindOption>,
    mut state_q: Query<&mut ShapeKindState, With<ShapeEditorWindow>>,
    mut trig_text_q: Query<&mut Text, With<ShapeKindTriggerText>>,
    mut menu_q: Query<&mut Node, With<ShapeKindMenu>>,
    mut all_opts_q: Query<(&ShapeKindOption, &mut BackgroundColor)>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    click.propagate(false);
    let Ok(opt) = opt_q.get(click.entity) else {
        return;
    };
    let idx = opt.0;
    if let Ok(mut st) = state_q.single_mut() {
        st.0 = idx;
    }
    if let Ok(mut txt) = trig_text_q.single_mut() {
        txt.0 = D2_SHAPE_KINDS[idx].to_string();
    }
    if let Ok(mut menu) = menu_q.single_mut() {
        menu.display = Display::None;
    }
    for (o, mut bg) in &mut all_opts_q {
        bg.0 = if o.0 == idx { SELECTED_BG } else { Color::NONE };
    }
}

pub fn on_cancel_shape(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<Entity, With<ShapeEditorWindow>>,
) {
    for e in &win_q {
        commands.entity(e).despawn();
    }
}

pub fn on_save_shape(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<(Entity, &ShapeEditorWindow, &ShapeKindState)>,
    mut inputs: ParamSet<(
        Query<&ImeInputBox, With<ShapeLabelInput>>,
        Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    )>,
    mut shapes: ParamSet<(Query<&mut CanvasShape>, Query<&CanvasShape>)>,
    children_q: Query<&Children>,
    mut text2d_q: Query<&mut Text2d>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_arrows: Query<&CanvasArrow>,
    mut state: ResMut<D2SourceState>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    let Ok((win_ent, editor, kind_state)) = win_q.single() else {
        return;
    };
    let new_label = inputs
        .p0()
        .single()
        .map(|b| b.value.replace(['\n', '\r'], "").trim().to_string())
        .ok();
    let new_kind = D2_SHAPE_KINDS.get(kind_state.0).copied();
    if let Ok(mut shape) = shapes.p0().get_mut(editor.shape_entity) {
        if let Some(lbl) = new_label {
            shape.label = if lbl.is_empty() {
                shape.id.clone()
            } else {
                lbl
            };
            if let Ok(children) = children_q.get(editor.shape_entity) {
                for child in children.iter() {
                    if let Ok(mut t2d) = text2d_q.get_mut(child) {
                        t2d.0 = shape.label.clone();
                    }
                }
            }
        }
        if let Some(k) = new_kind {
            shape.kind = k.to_string();
        }
    }
    commands.entity(win_ent).despawn();
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &shapes.p1(),
        &all_arrows,
        &mut state,
        &mut inputs.p1(),
        &mut text_q,
        &mut span_q,
    );
}

pub fn on_delete_shape(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<(Entity, &ShapeEditorWindow)>,
    mut shapes: ParamSet<(Query<&mut CanvasShape>, Query<&CanvasShape>)>,
    mut arrows: ParamSet<(
        Query<(
            Entity,
            &mut CanvasArrow,
            &ArrowHeadVisual,
            &ArrowLabelVisual,
        )>,
        Query<&CanvasArrow>,
    )>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    let Ok((win_ent, editor)) = win_q.single() else {
        return;
    };
    let target = editor.shape_entity;
    for (a_ent, mut arrow, heads, lbl) in &mut arrows.p0() {
        if arrow.nodes.iter().any(|n| n.entity == target) {
            for &h in &heads.0 {
                commands.entity(h).despawn();
            }
            commands.entity(lbl.0).despawn();
            arrow.nodes.clear();
            commands.entity(a_ent).despawn();
        }
    }
    if let Ok(mut shape) = shapes.p0().get_mut(target) {
        shape.id.clear();
    }
    commands.entity(target).despawn();
    commands.entity(win_ent).despawn();
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &shapes.p1(),
        &arrows.p1(),
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}
