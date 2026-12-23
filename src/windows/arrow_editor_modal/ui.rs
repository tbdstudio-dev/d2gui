use bevy::picking::events::PointerDrag;
use bevy::prelude::*;
use bevy::text::{FontSize, TextLayout};
use bevy::window::PrimaryWindow;
use vut::{
    BodyText, ColorPicker, GlassSurface, HasModifier, Slider, ThemedStyle, ToggleSwitch, UiButton,
    VutEnvironment, Widget,
};
use vut_core::{OklchColor, TextRole};

use super::{
    ArrowChainPreviewText, ArrowDirectionDropdownLabel, ArrowEditorField, ArrowEditorScrollBody,
    ArrowEditorWindow, CancelArrowEditorEvent, DeleteArrowEditorEvent, SaveArrowEditorEvent,
    format_chain_preview,
};
use crate::canvas::arrow::ArrowDirection;
use crate::canvas::{CanvasArrow, CanvasShape, OpenArrowEditorEvent};
use crate::ime_input::spawn_ime_input;
use crate::ui::UiRootEntity;
use crate::ui::dropdown::{spawn_dropdown, spawn_dropdown_option};
use crate::windows::safe_despawn;
use crate::windows::shape_editor_modal::ShapeEditorWindow;

pub(super) fn on_open_arrow_editor(
    trigger: On<OpenArrowEditorEvent>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    existing_arrow_q: Query<Entity, With<ArrowEditorWindow>>,
    existing_shape_q: Query<Entity, With<ShapeEditorWindow>>,
    arrows: Query<&CanvasArrow>,
) {
    for ent in &existing_arrow_q {
        safe_despawn(&mut commands, ent);
    }
    for ent in &existing_shape_q {
        safe_despawn(&mut commands, ent);
    }

    let arrow_ent = trigger.0;
    let Ok(arrow) = arrows.get(arrow_ent) else {
        return;
    };

    let env = VutEnvironment::default();

    let win_w = 420.0_f32;
    let (center_x, top_y, max_win_h) = if let Ok(win) = window_q.single() {
        (
            ((win.width() - win_w) * 0.5).max(16.0),
            60.0_f32,
            (win.height() - 80.0).max(420.0),
        )
    } else {
        (450.0, 60.0, 920.0)
    };

    commands.entity(ui_root.0).with_children(|root| {
        root.spawn((
            ArrowEditorWindow {
                arrow_entity: arrow_ent,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(center_x),
                top: Val::Px(top_y),
                width: Val::Px(win_w),
                height: Val::Auto,
                max_height: Val::Px(max_win_h),
                padding: UiRect::all(Val::Px(16.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            },
            ThemedStyle::glass(3),
            GlassSurface::frosted(3),
            ZIndex(30),
        ))
        .with_children(|win| {
            spawn_editor_header(win, &env);
            spawn_editor_body(win, &env, arrow);
            spawn_editor_footer(win, &env);
        });
    });
}

fn spawn_editor_header(win: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    win.spawn((
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::vertical(Val::Px(4.0)),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::default(),
    ))
    .observe(
        |mut drag: On<PointerDrag>,
         window_q: Query<&Window, With<PrimaryWindow>>,
         mut win_q: Query<(&mut Node, &ComputedNode), With<ArrowEditorWindow>>| {
            drag.propagate(false);
            let Ok((mut node, computed)) = win_q.single_mut() else {
                return;
            };
            let (max_x, max_y) = if let Ok(w) = window_q.single() {
                let inv = computed.inverse_scale_factor();
                let w_px = computed.size().x * inv;
                ((w.width() - w_px).max(0.0), (w.height() - 48.0).max(0.0))
            } else {
                (1600.0, 900.0)
            };
            if let Val::Px(x) = node.left {
                node.left = Val::Px((x + drag.delta.x).clamp(0.0, max_x));
            }
            if let Val::Px(y) = node.top {
                node.top = Val::Px((y + drag.delta.y).clamp(0.0, max_y));
            }
        },
    )
    .with_children(|header| {
        header.spawn((
            Text::new("Edit Arrow"),
            TextFont {
                font_size: FontSize::Px(16.0),
                ..default()
            },
            ThemedStyle::text(TextRole::Title, vut::InkRole::OnSurface),
            Pickable::IGNORE,
        ));

        UiButton::ghost("×")
            .on_click(|cmds| cmds.trigger(CancelArrowEditorEvent))
            .spawn(header, env);
    });
}

fn parse_hex_to_oklch(hex: Option<&str>, fallback: OklchColor) -> OklchColor {
    let Some(raw) = hex else {
        return fallback;
    };
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 {
        return fallback;
    }
    let Ok(r) = u8::from_str_radix(&s[0..2], 16) else {
        return fallback;
    };
    let Ok(g) = u8::from_str_radix(&s[2..4], 16) else {
        return fallback;
    };
    let Ok(b) = u8::from_str_radix(&s[4..6], 16) else {
        return fallback;
    };
    vut_core::RgbaColor::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        1.0,
    )
    .to_oklch()
}
fn spawn_editor_body(win: &mut ChildSpawnerCommands, env: &VutEnvironment, arrow: &CanvasArrow) {
    let chain_text = format_chain_preview(arrow);
    let initial_label = arrow
        .label
        .clone()
        .unwrap_or_default()
        .replace(['\n', '\r'], "");
    let init_stroke_oklch = parse_hex_to_oklch(
        arrow.style.stroke.as_deref(),
        OklchColor::new(0.68, 0.16, 240.0),
    );

    let body_ent = win
        .spawn((
            ArrowEditorScrollBody,
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 1.0,
                padding: UiRect::horizontal(Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            ScrollPosition::default(),
        ))
        .with_children(|body| {
            // 1. 連線關係即時預覽
            body.spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                ThemedStyle::glass(2),
                GlassSurface::frosted(2),
            ))
            .with_children(|badge| {
                badge.spawn((
                    ArrowChainPreviewText,
                    Text::new(chain_text),
                    TextFont {
                        font_size: FontSize::Px(13.5),
                        ..default()
                    },
                    ThemedStyle::text(TextRole::Body, vut::InkRole::OnSurface),
                    TextLayout::no_wrap(),
                ));
            });

            // 2. Label 文字輸入
            BodyText::muted("Label").spawn(body, env);
            let lbl = spawn_ime_input(body, initial_label);
            body.commands().entity(lbl).insert(ArrowEditorField::Label);

            // 3. 線段分類 Dropdown (--, ->, <-, <->)
            BodyText::muted("Direction").spawn(body, env);
            spawn_dropdown(
                body,
                env,
                arrow.direction.as_d2_str(),
                360.0,
                360.0,
                None,
                ArrowDirectionDropdownLabel,
                move |menu| {
                    for dir in ArrowDirection::ALL {
                        let dir_str = dir.as_d2_str();
                        spawn_dropdown_option(menu, dir_str, move |cmds| {
                            cmds.queue(move |world: &mut World| {
                                let target = world
                                    .query::<&ArrowEditorWindow>()
                                    .iter(world)
                                    .next()
                                    .map(|w| w.arrow_entity);
                                let mut next_preview = None;
                                if let Some(ent) = target {
                                    if let Some(mut ar) = world.get::<CanvasArrow>(ent).cloned() {
                                        ar.direction = dir;
                                        next_preview = Some(format_chain_preview(&ar));
                                        crate::canvas::action::CanvasAction::PreviewArrow(ent, ar)
                                            .apply(world);
                                    }
                                }
                                if let Some(mut txt) = world
                                    .query_filtered::<&mut Text, With<ArrowDirectionDropdownLabel>>(
                                    )
                                    .iter_mut(world)
                                    .next()
                                {
                                    txt.0 = dir_str.to_string();
                                }
                                if let Some(preview) = next_preview {
                                    if let Some(mut ptxt) = world
                                        .query_filtered::<&mut Text, With<ArrowChainPreviewText>>()
                                        .iter_mut(world)
                                        .next()
                                    {
                                        ptxt.0 = preview;
                                    }
                                }
                            });
                        });
                    }
                },
            );

            // 4. 線段粗細 (vut::Slider)
            let sw = Slider::new("Stroke Width (0 = Default)")
                .min(0.0)
                .max(12.0)
                .initial_value(f32::from(arrow.style.stroke_width.unwrap_or(0)))
                .decimals(0)
                .with_label(true)
                .with_value_readout(true)
                .width(Val::Percent(100.0))
                .spawn(body, env);
            body.commands()
                .entity(sw)
                .insert(ArrowEditorField::StrokeWidthSlider);

            // 5. 線段顏色 (vut::ToggleSwitch + vut::ColorPicker)
            let st = ToggleSwitch::new("Custom Stroke Color (style.stroke)")
                .start_on(arrow.style.stroke.is_some())
                .full_width(true)
                .spawn(body, env);
            body.commands()
                .entity(st)
                .insert(ArrowEditorField::StrokeToggle);

            let sp = ColorPicker::new("Stroke Palette", init_stroke_oklch).spawn(body, env);
            body.commands()
                .entity(sp)
                .insert(ArrowEditorField::StrokePicker);

            // 6. 流動動畫 (vut::ToggleSwitch)
            let anim_t = ToggleSwitch::new("Animated Flow (style.animated)")
                .start_on(arrow.style.animated)
                .full_width(true)
                .spawn(body, env);
            body.commands()
                .entity(anim_t)
                .insert(ArrowEditorField::AnimatedToggle);
        })
        .id();

    win.commands().queue(move |world: &mut World| {
        let children: Vec<Entity> = world
            .get::<Children>(body_ent)
            .map(|c| c.iter().collect())
            .unwrap_or_default();
        for child in children {
            if let Some(mut node) = world.get_mut::<Node>(child) {
                node.flex_shrink = 0.0;
            }
        }
    });
}

fn spawn_editor_footer(win: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    win.spawn(Node {
        width: Val::Percent(100.0),
        flex_shrink: 0.0,
        margin: UiRect::top(Val::Px(4.0)),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|footer| {
        UiButton::ghost("Delete")
            .on_click(|cmds| cmds.trigger(DeleteArrowEditorEvent))
            .spawn(footer, env);

        footer
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|right| {
                UiButton::outline("Cancel")
                    .on_click(|cmds| cmds.trigger(CancelArrowEditorEvent))
                    .spawn(right, env);

                UiButton::solid("Save")
                    .on_click(|cmds| cmds.trigger(SaveArrowEditorEvent))
                    .spawn(right, env);
            });
    });
}

pub(super) fn choose_arrow(
    event: On<crate::canvas::arrow::ChooseArrowEvent>,
    mode: Res<crate::canvas::CanvasToolMode>,
    mut commands: Commands,
    root: Res<UiRootEntity>,
    windows: Query<&Window, With<PrimaryWindow>>,
    arrows: Query<&CanvasArrow>,
    shapes: Query<&CanvasShape>,
) {
    let env = VutEnvironment::default();
    let on_left = windows
        .single()
        .is_ok_and(|w| w.cursor_position().is_some_and(|p| p.x > w.width() * 0.5));
    let mut panel = commands.spawn((
        crate::windows::BlockingModal,
        ChildOf(root.0),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(64.),
            left: if on_left { Val::Px(16.) } else { Val::Auto },
            right: if on_left { Val::Auto } else { Val::Px(16.) },
            width: Val::Px(420.),
            max_width: Val::Percent(94.),
            max_height: Val::Percent(75.),
            padding: UiRect::all(Val::Px(16.)),
            border_radius: BorderRadius::all(Val::Px(12.)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.),
            ..default()
        },
        ThemedStyle::glass(3),
        GlassSurface::frosted(3),
        ZIndex(300),
    ));
    let deleting = *mode == crate::canvas::CanvasToolMode::Delete;
    if deleting {
        panel.insert(crate::canvas::arrow::DeletePicker);
    }
    let id = panel.id();
    panel.with_children(|win| {
        BodyText::muted(if deleting {
            "Choose a connection to delete"
        } else {
            "Choose a connection"
        })
        .spawn(win, &env);
        win.spawn((
            ArrowEditorScrollBody,
            ScrollPosition::default(),
            Node {
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                row_gap: Val::Px(8.),
                ..default()
            },
        ))
        .with_children(|list| {
            for (index, &entity) in event.0.iter().enumerate() {
                let Ok(arrow) = arrows.get(entity) else {
                    continue;
                };
                let chain = arrow
                    .nodes
                    .iter()
                    .map(|node| {
                        let label = shapes
                            .get(node.entity)
                            .ok()
                            .map(|shape| shape.label.as_str());
                        node_caption(&node.shape_id, label)
                    })
                    .collect::<Vec<_>>()
                    .join(&format!("  {}  ", arrow.direction.as_d2_str()));
                let mut text = format!("{}. {}", index + 1, chain);
                if let Some(label) = arrow.label.as_deref().filter(|s| !s.is_empty()) {
                    text.push_str("  ·  ");
                    text.push_str(label);
                }
                let button = if deleting {
                    // UiButton's default click callback also accepts secondary clicks.
                    let button = UiButton::outline(text).spawn(list, &env);
                    list.commands().entity(button).observe(
                        move |click: On<PointerClick>,
                              mut cmds: Commands,
                              mode: Res<crate::canvas::CanvasToolMode>| {
                            if click.button == PointerButton::Primary
                                && *mode == crate::canvas::CanvasToolMode::Delete
                            {
                                safe_despawn(&mut cmds, id);
                                cmds.queue(crate::canvas::action::CanvasAction::DeleteArrow(
                                    entity,
                                ));
                            }
                        },
                    );
                    button
                } else {
                    UiButton::outline(text)
                        .on_click(move |cmds| {
                            safe_despawn(cmds, id);
                            cmds.trigger(OpenArrowEditorEvent(entity));
                        })
                        .spawn(list, &env)
                };
                list.commands()
                    .entity(button)
                    .insert(crate::canvas::arrow::ArrowOption(entity));
            }
        });
        UiButton::ghost("Cancel")
            .on_click(move |cmds| safe_despawn(cmds, id))
            .spawn(win, &env);
    });
}

fn node_caption(id: &str, label: Option<&str>) -> String {
    match label.map(str::trim) {
        Some(name) if !name.is_empty() && name != id => format!("{id} ({name})"),
        _ => id.to_owned(),
    }
}

#[test]
fn connection_picker_shows_distinct_shape_labels() {
    assert_eq!(node_caption("x7q", Some(" API ")), "x7q (API)");
    for label in [None, Some(" "), Some("x7q")] {
        assert_eq!(node_caption("x7q", label), "x7q");
    }
}
