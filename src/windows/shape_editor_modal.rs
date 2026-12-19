use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::events::PointerDrag;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use vut::{
    BodyText, ColorPicker, ColorPickerState, GlassSurface, HasModifier, Slider, SliderState,
    ThemedStyle, ToggleSwitch, ToggleSwitchState, UiButton, VutEnvironment, Widget,
};
use vut_core::{OklchColor, TextRole};

use crate::canvas::shape::ShapeTitleText;
use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars, OpenShapeEditorEvent};
use crate::ime_input::{ImeInputBox, spawn_ime_input};
use crate::ui::UiRootEntity;
use crate::ui::dropdown::{
    DropdownPortal, close_all_dropdowns, spawn_dropdown, spawn_dropdown_option,
};
use crate::windows::d2_source_code::graph_to_code::build_d2_source_string;
use crate::windows::d2_source_code::{D2SourceCodeTextArea, D2SourceState};
use crate::windows::safe_despawn;

const SHAPE_KINDS: &[&str] = &[
    "rectangle",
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
    "class",
    "sql_table",
];

#[derive(Component)]
pub struct ShapeEditorWindow {
    pub shape_entity: Entity,
    pub label_input: Entity,
    pub icon_input: Entity,
    pub selected_kind: String,
    pub fill_toggle: Entity,
    pub fill_picker: Entity,
    pub stroke_toggle: Entity,
    pub stroke_picker: Entity,
    pub stroke_width_slider: Entity,
    pub stroke_dash_slider: Entity,
    pub radius_slider: Entity,
    pub shadow_toggle: Entity,
    pub three_d_toggle: Entity,
}

#[derive(Component)]
struct ShapeKindDropdownLabel;

#[derive(Component)]
struct ShapeEditorScrollBody;

#[derive(Event)]
struct SaveShapeEditorEvent;

#[derive(Event)]
struct CancelShapeEditorEvent;
pub struct ShapeEditorPlugin;

impl Plugin for ShapeEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_open_shape_editor)
            .add_observer(on_save_shape_editor)
            .add_observer(on_cancel_shape_editor)
            .add_systems(
                Update,
                (scroll_shape_editor_body, sync_shape_editor_readouts),
            );
    }
}

use vut::widgets::slider::{SliderFill, SliderThumb, SliderValueText};

fn sync_shape_editor_readouts(
    ed_q: Query<&ShapeEditorWindow>,
    slider_q: Query<&SliderState, Changed<SliderState>>,
    children_q: Query<&Children>,
    mut text_q: Query<&mut Text, With<SliderValueText>>,
    mut fill_q: Query<&mut Node, (With<SliderFill>, Without<SliderThumb>)>,
    mut thumb_q: Query<&mut Node, (With<SliderThumb>, Without<SliderFill>)>,
) {
    let Ok(ed) = ed_q.single() else {
        return;
    };

    let sliders = [
        ed.stroke_width_slider,
        ed.stroke_dash_slider,
        ed.radius_slider,
    ];

    for slider_ent in sliders {
        let Ok(state) = slider_q.get(slider_ent) else {
            continue;
        };

        let span = (state.max - state.min).max(f32::EPSILON);
        let ratio = ((state.current - state.min) / span).clamp(0.0, 1.0);
        let pct = ratio * 100.0;
        let formatted_val = format!("{:.0}", state.current.round());

        let mut stack = vec![slider_ent];
        while let Some(curr) = stack.pop() {
            if let Ok(mut txt) = text_q.get_mut(curr) {
                if txt.0 != formatted_val {
                    txt.0 = formatted_val.clone();
                }
            }
            if let Ok(mut fill_node) = fill_q.get_mut(curr) {
                fill_node.width = Val::Percent(pct);
            }
            if let Ok(mut thumb_node) = thumb_q.get_mut(curr) {
                thumb_node.left = Val::Percent(pct);
            }
            if let Ok(kids) = children_q.get(curr) {
                stack.extend(kids.iter());
            }
        }
    }
}

fn scroll_shape_editor_body(
    mut wheel_evr: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut body_q: Query<
        (&ComputedNode, &UiGlobalTransform, &mut ScrollPosition),
        With<ShapeEditorScrollBody>,
    >,
) {
    let mut delta_y = 0.0;
    for ev in wheel_evr.read() {
        let dy = match ev.unit {
            MouseScrollUnit::Line => ev.y * 28.0,
            MouseScrollUnit::Pixel => ev.y,
        };
        delta_y -= dy;
    }
    if delta_y == 0.0 {
        return;
    }
    let Ok(win) = windows.single() else {
        return;
    };
    let Some(cursor) = win.cursor_position() else {
        return;
    };

    for (computed, tf, mut scroll) in &mut body_q {
        let inv_scale = computed.inverse_scale_factor();
        let center = tf.translation * inv_scale;
        let half = computed.size() * inv_scale * 0.5;
        if cursor.x >= center.x - half.x
            && cursor.x <= center.x + half.x
            && cursor.y >= center.y - half.y
            && cursor.y <= center.y + half.y
        {
            let max_scroll = ((computed.content_size().y - computed.size().y) * inv_scale).max(0.0);
            scroll.y = (scroll.y + delta_y).clamp(0.0, max_scroll);
        }
    }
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
fn on_open_shape_editor(
    trigger: On<OpenShapeEditorEvent>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    existing_q: Query<Entity, With<ShapeEditorWindow>>,
    shapes: Query<&CanvasShape>,
) {
    for ent in &existing_q {
        safe_despawn(&mut commands, ent);
    }

    let shape_ent = trigger.0;
    let Ok(shape) = shapes.get(shape_ent) else {
        return;
    };

    let env = VutEnvironment::default();
    let initial_label = shape.label.clone();
    let initial_icon = shape.icon.clone().unwrap_or_default();
    let initial_kind = if shape.kind.is_empty() {
        "rectangle".to_string()
    } else {
        shape.kind.clone()
    };

    let has_fill = shape.style.fill.is_some();
    let init_fill_oklch = parse_hex_to_oklch(
        shape.style.fill.as_deref(),
        OklchColor::new(0.65, 0.18, 255.0),
    );
    let has_stroke = shape.style.stroke.is_some();
    let init_stroke_oklch = parse_hex_to_oklch(
        shape.style.stroke.as_deref(),
        OklchColor::new(0.70, 0.16, 205.0),
    );
    let init_stroke_w = f32::from(shape.style.stroke_width.unwrap_or(0));
    let init_stroke_dash = f32::from(shape.style.stroke_dash.unwrap_or(0));
    let init_radius = f32::from(shape.style.border_radius.unwrap_or(0));
    let init_shadow = shape.style.shadow;
    let init_three_d = shape.style.three_d;

    let win_w = 420.0_f32;
    let max_win_h = if let Ok(win) = window_q.single() {
        (win.height() - 80.0).max(420.0)
    } else {
        920.0
    };
    let (center_x, top_y) = if let Ok(win) = window_q.single() {
        (((win.width() - win_w) * 0.5).max(16.0), 60.0_f32)
    } else {
        (450.0, 60.0)
    };

    commands.entity(ui_root.0).with_children(|root| {
        let mut label_input = Entity::PLACEHOLDER;
        let mut icon_input = Entity::PLACEHOLDER;
        let mut fill_toggle = Entity::PLACEHOLDER;
        let mut fill_picker = Entity::PLACEHOLDER;
        let mut stroke_toggle = Entity::PLACEHOLDER;
        let mut stroke_picker = Entity::PLACEHOLDER;
        let mut stroke_width_slider = Entity::PLACEHOLDER;
        let mut stroke_dash_slider = Entity::PLACEHOLDER;
        let mut radius_slider = Entity::PLACEHOLDER;
        let mut shadow_toggle = Entity::PLACEHOLDER;
        let mut three_d_toggle = Entity::PLACEHOLDER;

        let win_ent = root
            .spawn((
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
                win.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new(format!("Edit Shape: {}", shape.id)),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        ThemedStyle::text(TextRole::Title, vut::InkRole::OnSurface),
                    ));

                    UiButton::ghost("×")
                        .on_click(|cmds| cmds.trigger(CancelShapeEditorEvent))
                        .spawn(header, &env);
                });

                let body_ent = win
                    .spawn((
                        ShapeEditorScrollBody,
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
                        BodyText::muted("Label").spawn(body, &env);
                        label_input = spawn_ime_input(body, initial_label);

                        BodyText::muted("Shape Type").spawn(body, &env);
                        let init_k = initial_kind.clone();
                        spawn_dropdown(
                            body,
                            &env,
                            init_k,
                            360.0,
                            360.0,
                            Some(220.0),
                            ShapeKindDropdownLabel,
                            move |menu| {
                                for &kind in SHAPE_KINDS {
                                    spawn_dropdown_option(menu, kind, move |cmds| {
                                        cmds.queue(move |world: &mut World| {
                                            if let Some(mut ed) = world
                                                .query::<&mut ShapeEditorWindow>()
                                                .iter_mut(world)
                                                .next()
                                            {
                                                ed.selected_kind = kind.to_string();
                                            }
                                            if let Some(mut txt) = world
                                                .query_filtered::<&mut Text, With<ShapeKindDropdownLabel>>()
                                                .iter_mut(world)
                                                .next()
                                            {
                                                txt.0 = kind.to_string();
                                            }
                                        });
                                    });
                                }
                            },
                        );

                        BodyText::muted("Icon URL (optional)").spawn(body, &env);
                        icon_input = spawn_ime_input(body, initial_icon);

                        fill_toggle = ToggleSwitch::new("Custom Fill (style.fill)")
                            .start_on(has_fill)
                            .full_width(true)
                            .spawn(body, &env);
                        fill_picker = ColorPicker::new("Fill Palette", init_fill_oklch)
                            .spawn(body, &env);

                        stroke_toggle = ToggleSwitch::new("Custom Stroke (style.stroke)")
                            .start_on(has_stroke)
                            .full_width(true)
                            .spawn(body, &env);
                        stroke_picker = ColorPicker::new("Stroke Palette", init_stroke_oklch)
                            .spawn(body, &env);

                        stroke_width_slider = Slider::new("Stroke Width")
                            .min(0.0)
                            .max(8.0)
                            .initial_value(init_stroke_w)
                            .decimals(0)
                            .with_label(true)
                            .with_value_readout(true)
                            .width(Val::Percent(100.0))
                            .spawn(body, &env);

                        stroke_dash_slider = Slider::new("Stroke Dash")
                            .min(0.0)
                            .max(10.0)
                            .initial_value(init_stroke_dash)
                            .decimals(0)
                            .with_label(true)
                            .with_value_readout(true)
                            .width(Val::Percent(100.0))
                            .spawn(body, &env);

                        radius_slider = Slider::new("Border Radius")
                            .min(0.0)
                            .max(32.0)
                            .initial_value(init_radius)
                            .decimals(0)
                            .with_label(true)
                            .with_value_readout(true)
                            .width(Val::Percent(100.0))
                            .spawn(body, &env);

                        shadow_toggle = ToggleSwitch::new("Shadow (style.shadow)")
                            .start_on(init_shadow)
                            .full_width(true)
                            .spawn(body, &env);

                        three_d_toggle = ToggleSwitch::new("3D Box (rectangle / square only)")
                            .start_on(init_three_d)
                            .full_width(true)
                            .spawn(body, &env);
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

                win.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::End,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|footer| {
                    UiButton::outline("Cancel")
                        .on_click(|cmds| cmds.trigger(CancelShapeEditorEvent))
                        .spawn(footer, &env);

                    UiButton::solid("Save")
                        .on_click(|cmds| cmds.trigger(SaveShapeEditorEvent))
                        .spawn(footer, &env);
                });
            })
            .id();

        root.commands().entity(win_ent).insert(ShapeEditorWindow {
            shape_entity: shape_ent,
            label_input,
            icon_input,
            selected_kind: initial_kind,
            fill_toggle,
            fill_picker,
            stroke_toggle,
            stroke_picker,
            stroke_width_slider,
            stroke_dash_slider,
            radius_slider,
            shadow_toggle,
            three_d_toggle,
        });
    });
}

fn on_cancel_shape_editor(
    _trigger: On<CancelShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<Entity, With<ShapeEditorWindow>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for win_ent in &ed_q {
        safe_despawn(&mut commands, win_ent);
    }
}

fn on_save_shape_editor(
    _trigger: On<SaveShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ShapeEditorWindow)>,
    input_q: Query<&ImeInputBox, Without<D2SourceCodeTextArea>>,
    toggle_q: Query<&ToggleSwitchState>,
    color_q: Query<&ColorPickerState>,
    slider_q: Query<&SliderState>,
    mut shapes: Query<(&mut CanvasShape, &Children)>,
    mut title_q: Query<&mut Text2d, With<ShapeTitleText>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);

    let Ok((win_ent, ed)) = ed_q.single() else {
        return;
    };

    if let Ok((mut shape, children)) = shapes.get_mut(ed.shape_entity) {
        if let Ok(input) = input_q.get(ed.label_input) {
            let trimmed = input.value.trim();
            if !trimmed.is_empty() {
                shape.label = trimmed.to_string();
                for &child in children {
                    if let Ok(mut t2d) = title_q.get_mut(child) {
                        t2d.0 = shape.label.clone();
                    }
                }
            }
        }

        shape.kind = ed.selected_kind.clone();

        if let Ok(icon_box) = input_q.get(ed.icon_input) {
            let trimmed = icon_box.value.trim();
            shape.icon = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }

        let fill_enabled = toggle_q.get(ed.fill_toggle).is_ok_and(|s| s.is_on);
        shape.style.fill = if fill_enabled {
            color_q
                .get(ed.fill_picker)
                .ok()
                .map(|c| c.color.to_rgba().to_hex_string())
        } else {
            None
        };

        let stroke_enabled = toggle_q.get(ed.stroke_toggle).is_ok_and(|s| s.is_on);
        shape.style.stroke = if stroke_enabled {
            color_q
                .get(ed.stroke_picker)
                .ok()
                .map(|c| c.color.to_rgba().to_hex_string())
        } else {
            None
        };

        shape.style.stroke_width = slider_q.get(ed.stroke_width_slider).ok().and_then(|s| {
            let v = s.current.round() as u8;
            (v > 0).then_some(v)
        });
        shape.style.stroke_dash = slider_q.get(ed.stroke_dash_slider).ok().and_then(|s| {
            let v = s.current.round() as u8;
            (v > 0).then_some(v)
        });
        shape.style.border_radius = slider_q.get(ed.radius_slider).ok().and_then(|s| {
            let v = s.current.round() as u8;
            (v > 0).then_some(v)
        });

        shape.style.shadow = toggle_q.get(ed.shadow_toggle).is_ok_and(|s| s.is_on);
        shape.style.three_d = toggle_q.get(ed.three_d_toggle).is_ok_and(|s| s.is_on);
        shape.style.sanitize_for_kind(&ed.selected_kind);
    }

    safe_despawn(&mut commands, win_ent);

    commands.queue(|world: &mut World| {
        let new_code = {
            let mut dirs_q = world.query::<&CanvasDirection>();
            let mut vars_q = world.query::<&CanvasVars>();
            let mut shapes_q = world.query::<&CanvasShape>();
            let mut arrows_q = world.query::<&CanvasArrow>();
            build_d2_source_string(
                &dirs_q.query(world),
                &vars_q.query(world),
                &shapes_q.query(world),
                &arrows_q.query(world),
            )
        };

        if let Some(mut state) = world.get_resource_mut::<D2SourceState>() {
            state.code = new_code.clone();
        }

        let mut text_updates = Vec::new();
        let mut area_q = world.query_filtered::<&mut ImeInputBox, With<D2SourceCodeTextArea>>();
        for mut area in area_q.iter_mut(world) {
            area.value = new_code.clone();
            text_updates.push(area.text_entity);
        }
        for text_ent in text_updates {
            if let Some(mut txt) = world.get_mut::<Text>(text_ent) {
                txt.0 = new_code.clone();
            }
        }
    });
}
