use bevy::prelude::*;
use bevy::text::{FontSize, TextLayout};
use bevy::window::PrimaryWindow;
use vut::{ButtonShape, HasModifier, SubWindow, UiButton, VutEnvironment, Widget};

use super::actions::{
    on_cancel_editor, on_delete_arrow, on_save_arrow, on_select_direction, on_select_stroke_color,
    on_select_stroke_width, on_toggle_animated,
};
use super::{
    AnimatedCheckboxBtn, AnimatedCheckmarkText, ArrowChainPreviewText, ArrowEditorWindow,
    ArrowLabelInput, COLOR_PRESETS, DirectionOptionBtn, StrokeColorOptionBtn, StrokeWidthOptionBtn,
    WIDTH_PRESETS,
};
use crate::canvas::arrow::ArrowDirection;
use crate::canvas::{CanvasArrow, OpenArrowEditorEvent};
use crate::ime_input::spawn_ime_input;
use crate::ui::UiRootEntity;
use crate::windows::safe_despawn;
use crate::windows::shape_editor_modal::ShapeEditorWindow;

fn format_chain_preview(arrow: &CanvasArrow, dir: ArrowDirection) -> String {
    let sep = format!("  {}  ", dir.as_d2_str());
    arrow
        .nodes
        .iter()
        .map(|n| n.shape_id.as_str())
        .collect::<Vec<_>>()
        .join(&sep)
}

pub(super) fn on_open_arrow_editor(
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

    let draft_direction = arrow.direction;
    let draft_style = arrow.style.clone();
    let chain_text = format_chain_preview(arrow, draft_direction);

    let (win_w, win_h) = (380.0, 430.0);
    let (left_px, top_px) = window_q
        .single()
        .map(|w| {
            (
                ((w.width() - win_w) * 0.5).max(40.0),
                ((w.height() - win_h) * 0.5).max(40.0),
            )
        })
        .unwrap_or((460.0, 180.0));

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
            ArrowEditorWindow {
                arrow_entity,
                draft_direction,
                draft_style,
            },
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
                    // 1. 連線關係預覽 Badge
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
                            ArrowChainPreviewText,
                            Text::new(chain_text),
                            TextFont {
                                font_size: FontSize::Px(13.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.55, 0.84, 1.0)),
                            TextLayout::no_wrap(),
                        ));
                    });

                    // 2. Label 文字輸入框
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
                                    Val::Px(36.0),
                                    Val::Px(36.0),
                                    Val::Px(36.0),
                                    Overflow::clip(),
                                );
                            }
                        });
                    });
                    // 3. Direction 方向選擇 (--, ->, <-, <->)
                    wrap.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(|field| {
                        field.spawn((
                            Text::new("Direction"),
                            TextFont {
                                font_size: FontSize::Px(12.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.72, 0.76, 0.84)),
                        ));
                        field
                            .spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|row| {
                                for dir in ArrowDirection::ALL {
                                    row.spawn((
                                        DirectionOptionBtn(dir),
                                        Node {
                                            flex_grow: 1.0,
                                            height: Val::Px(30.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border_radius: BorderRadius::all(Val::Px(6.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
                                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14)),
                                        Pickable::default(),
                                    ))
                                    .with_children(|btn| {
                                        btn.spawn((
                                            Text::new(dir.as_d2_str()),
                                            TextFont {
                                                font_size: FontSize::Px(13.0),
                                                ..default()
                                            },
                                            TextColor(Color::WHITE),
                                            Pickable::IGNORE,
                                        ));
                                    })
                                    .observe(on_select_direction);
                                }
                            });
                    });

                    // 4. Stroke Color 色票選擇
                    wrap.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(|field| {
                        field.spawn((
                            Text::new("Stroke Color"),
                            TextFont {
                                font_size: FontSize::Px(12.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.72, 0.76, 0.84)),
                        ));
                        field
                            .spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(8.0),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|row| {
                                for (_name, hex_opt, swatch_col) in COLOR_PRESETS {
                                    let opt_owned = hex_opt.map(str::to_string);
                                    row.spawn((
                                        StrokeColorOptionBtn(opt_owned),
                                        Node {
                                            width: Val::Px(26.0),
                                            height: Val::Px(26.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border_radius: BorderRadius::all(Val::Px(13.0)),
                                            border: UiRect::all(Val::Px(2.0)),
                                            ..default()
                                        },
                                        BackgroundColor(swatch_col),
                                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                                        Pickable::default(),
                                    ))
                                    .with_children(|btn| {
                                        if hex_opt.is_none() {
                                            btn.spawn((
                                                Text::new("A"),
                                                TextFont {
                                                    font_size: FontSize::Px(11.0),
                                                    ..default()
                                                },
                                                TextColor(Color::srgb(0.1, 0.12, 0.16)),
                                                Pickable::IGNORE,
                                            ));
                                        }
                                    })
                                    .observe(on_select_stroke_color);
                                }
                            });
                    });

                    // 5. Stroke Width 粗細與 Animated 流水效果 Checkbox
                    wrap.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::FlexEnd,
                        column_gap: Val::Px(12.0),
                        ..default()
                    })
                    .with_children(|split| {
                        split
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(5.0),
                                ..default()
                            })
                            .with_children(|field| {
                                field.spawn((
                                    Text::new("Stroke Width"),
                                    TextFont {
                                        font_size: FontSize::Px(12.5),
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.72, 0.76, 0.84)),
                                ));
                                field
                                    .spawn(Node {
                                        flex_direction: FlexDirection::Row,
                                        column_gap: Val::Px(4.0),
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        for (label, width_opt) in WIDTH_PRESETS {
                                            row.spawn((
                                                StrokeWidthOptionBtn(width_opt),
                                                Node {
                                                    padding: UiRect::axes(
                                                        Val::Px(8.0),
                                                        Val::Px(5.0),
                                                    ),
                                                    justify_content: JustifyContent::Center,
                                                    align_items: AlignItems::Center,
                                                    border_radius: BorderRadius::all(Val::Px(5.0)),
                                                    border: UiRect::all(Val::Px(1.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
                                                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14)),
                                                Pickable::default(),
                                            ))
                                            .with_children(|btn| {
                                                btn.spawn((
                                                    Text::new(label),
                                                    TextFont {
                                                        font_size: FontSize::Px(12.0),
                                                        ..default()
                                                    },
                                                    TextColor(Color::WHITE),
                                                    Pickable::IGNORE,
                                                ));
                                            })
                                            .observe(on_select_stroke_width);
                                        }
                                    });
                            });
                        split
                            .spawn((
                                AnimatedCheckboxBtn,
                                Node {
                                    height: Val::Px(30.0),
                                    padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(7.0),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
                                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                                Pickable::default(),
                            ))
                            .with_children(|chk| {
                                chk.spawn((
                                    Node {
                                        width: Val::Px(15.0),
                                        height: Val::Px(15.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border_radius: BorderRadius::all(Val::Px(3.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.08, 0.10, 0.14, 0.9)),
                                    BorderColor::all(Color::srgba(0.45, 0.72, 1.0, 0.75)),
                                    Pickable::IGNORE,
                                ))
                                .with_children(|box_el| {
                                    box_el.spawn((
                                        AnimatedCheckmarkText,
                                        Text::new(""),
                                        TextFont {
                                            font_size: FontSize::Px(11.5),
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.40, 0.85, 1.0)),
                                        Pickable::IGNORE,
                                    ));
                                });
                                chk.spawn((
                                    Text::new("Animated"),
                                    TextFont {
                                        font_size: FontSize::Px(12.5),
                                        ..default()
                                    },
                                    TextColor(Color::WHITE),
                                    Pickable::IGNORE,
                                ));
                            })
                            .observe(on_toggle_animated);
                    });
                    // 分隔線
                    wrap.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(1.0),
                            margin: UiRect::top(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)),
                    ));
                    // 6. 底部按鈕列 (Delete / Cancel / Save)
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
pub(super) fn sync_arrow_editor_controls_visual(
    win_q: Query<&ArrowEditorWindow>,
    arrow_q: Query<&CanvasArrow>,
    mut preview_q: Query<&mut Text, (With<ArrowChainPreviewText>, Without<AnimatedCheckmarkText>)>,
    mut check_q: Query<&mut Text, (With<AnimatedCheckmarkText>, Without<ArrowChainPreviewText>)>,
    mut dir_btns: Query<
        (&DirectionOptionBtn, &mut BackgroundColor, &mut BorderColor),
        (
            Without<StrokeColorOptionBtn>,
            Without<StrokeWidthOptionBtn>,
            Without<AnimatedCheckboxBtn>,
        ),
    >,
    mut color_btns: Query<
        (&StrokeColorOptionBtn, &mut BorderColor),
        (
            Without<DirectionOptionBtn>,
            Without<StrokeWidthOptionBtn>,
            Without<AnimatedCheckboxBtn>,
        ),
    >,
    mut width_btns: Query<
        (
            &StrokeWidthOptionBtn,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (
            Without<DirectionOptionBtn>,
            Without<StrokeColorOptionBtn>,
            Without<AnimatedCheckboxBtn>,
        ),
    >,
    mut anim_btn_q: Query<
        (&mut BackgroundColor, &mut BorderColor),
        (
            With<AnimatedCheckboxBtn>,
            Without<DirectionOptionBtn>,
            Without<StrokeColorOptionBtn>,
            Without<StrokeWidthOptionBtn>,
        ),
    >,
) {
    let Ok(win) = win_q.single() else {
        return;
    };

    if let (Ok(arrow), Ok(mut preview_txt)) =
        (arrow_q.get(win.arrow_entity), preview_q.single_mut())
    {
        let next = format_chain_preview(arrow, win.draft_direction);
        if preview_txt.0 != next {
            preview_txt.0 = next;
        }
    }

    if let Ok(mut check_txt) = check_q.single_mut() {
        let mark = if win.draft_style.animated { "✓" } else { "" };
        if check_txt.0 != mark {
            check_txt.0 = mark.to_string();
        }
    }

    if let Ok((mut bg, mut border)) = anim_btn_q.single_mut() {
        if win.draft_style.animated {
            bg.0 = Color::srgba(0.22, 0.45, 0.78, 0.35);
            *border = BorderColor::all(Color::srgba(0.40, 0.75, 1.0, 0.85));
        } else {
            bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.05);
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16));
        }
    }

    for (btn, mut bg, mut border) in &mut dir_btns {
        if btn.0 == win.draft_direction {
            bg.0 = Color::srgba(0.22, 0.45, 0.78, 0.45);
            *border = BorderColor::all(Color::srgba(0.40, 0.75, 1.0, 0.90));
        } else {
            bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.05);
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14));
        }
    }

    for (btn, mut border) in &mut color_btns {
        if btn.0 == win.draft_style.stroke {
            *border = BorderColor::all(Color::WHITE);
        } else {
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.18));
        }
    }

    for (btn, mut bg, mut border) in &mut width_btns {
        if btn.0 == win.draft_style.stroke_width {
            bg.0 = Color::srgba(0.22, 0.45, 0.78, 0.45);
            *border = BorderColor::all(Color::srgba(0.40, 0.75, 1.0, 0.90));
        } else {
            bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.05);
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14));
        }
    }
}
