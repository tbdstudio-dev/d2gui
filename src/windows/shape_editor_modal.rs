use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::events::PointerDrag;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use vut::widgets::slider::{SliderFill, SliderThumb, SliderValueText};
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
    pub backup: CanvasShape,
}

#[derive(Component, Clone, Copy)]
enum EditorField {
    Label,
    Icon,
    FillToggle,
    FillPicker,
    StrokeToggle,
    StrokePicker,
    StrokeWidthSlider,
    StrokeDashSlider,
    RadiusSlider,
    ShadowToggle,
    ThreeDToggle,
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
                (
                    scroll_shape_editor_body,
                    sync_shape_editor_readouts,
                    sync_editor_to_canvas_shape,
                ),
            );
    }
}
fn sync_shape_editor_readouts(
    slider_q: Query<(Entity, &SliderState), Changed<SliderState>>,
    children_q: Query<&Children>,
    mut text_q: Query<&mut Text, With<SliderValueText>>,
    mut fill_q: Query<&mut Node, (With<SliderFill>, Without<SliderThumb>)>,
    mut thumb_q: Query<&mut Node, (With<SliderThumb>, Without<SliderFill>)>,
) {
    for (slider_ent, state) in &slider_q {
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
    let backup = shape.clone();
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
            ShapeEditorWindow {
                shape_entity: shape_ent,
                backup,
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
            spawn_editor_header(win, &env, &shape.id);
            spawn_editor_body(win, &env, shape);
            spawn_editor_footer(win, &env);
        });
    });
}

fn spawn_editor_header(win: &mut ChildSpawnerCommands, env: &VutEnvironment, shape_id: &str) {
    win.spawn(Node {
        width: Val::Percent(100.0),
        padding: UiRect::vertical(Val::Px(4.0)),
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    })
    .observe(
        |mut drag: On<PointerDrag>,
         window_q: Query<&Window, With<PrimaryWindow>>,
         mut win_q: Query<(&mut Node, &ComputedNode), With<ShapeEditorWindow>>| {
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
            Text::new(format!("Edit Shape: {shape_id}")),
            TextFont {
                font_size: FontSize::Px(16.0),
                ..default()
            },
            ThemedStyle::text(TextRole::Title, vut::InkRole::OnSurface),
            Pickable::IGNORE,
        ));

        UiButton::ghost("×")
            .on_click(|cmds| cmds.trigger(CancelShapeEditorEvent))
            .spawn(header, env);
    });
}
fn spawn_editor_body(win: &mut ChildSpawnerCommands, env: &VutEnvironment, shape: &CanvasShape) {
    let initial_label = shape.label.clone();
    let initial_icon = shape.icon.clone().unwrap_or_default();
    let initial_kind = if shape.kind.is_empty() {
        "rectangle".to_string()
    } else {
        shape.kind.clone()
    };

    let init_fill_oklch = parse_hex_to_oklch(
        shape.style.fill.as_deref(),
        OklchColor::new(0.65, 0.18, 255.0),
    );
    let init_stroke_oklch = parse_hex_to_oklch(
        shape.style.stroke.as_deref(),
        OklchColor::new(0.70, 0.16, 205.0),
    );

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
            BodyText::muted("Label").spawn(body, env);
            let lbl = spawn_ime_input(body, initial_label);
            body.commands().entity(lbl).insert(EditorField::Label);

            BodyText::muted("Shape Type").spawn(body, env);
            spawn_dropdown(
                body,
                env,
                initial_kind,
                360.0,
                360.0,
                Some(220.0),
                ShapeKindDropdownLabel,
                move |menu| {
                    for &kind in SHAPE_KINDS {
                        spawn_dropdown_option(menu, kind, move |cmds| {
                            cmds.queue(move |world: &mut World| {
                                let target = world
                                    .query::<&ShapeEditorWindow>()
                                    .iter(world)
                                    .next()
                                    .map(|w| w.shape_entity);
                                if let Some(ent) = target {
                                    if let Some(mut sh) = world.get_mut::<CanvasShape>(ent) {
                                        sh.kind = kind.to_string();
                                        sh.style.sanitize_for_kind(kind);
                                    }
                                }
                                if let Some(mut txt) = world
                                    .query_filtered::<&mut Text, With<ShapeKindDropdownLabel>>()
                                    .iter_mut(world)
                                    .next()
                                {
                                    txt.0 = kind.to_string();
                                }
                                sync_d2_code_in_world(world);
                            });
                        });
                    }
                },
            );

            BodyText::muted("Icon URL (optional)").spawn(body, env);
            let ic = spawn_ime_input(body, initial_icon);
            body.commands().entity(ic).insert(EditorField::Icon);

            let ft = ToggleSwitch::new("Custom Fill (style.fill)")
                .start_on(shape.style.fill.is_some())
                .full_width(true)
                .spawn(body, env);
            body.commands().entity(ft).insert(EditorField::FillToggle);

            let fp = ColorPicker::new("Fill Palette", init_fill_oklch).spawn(body, env);
            body.commands().entity(fp).insert(EditorField::FillPicker);

            let st = ToggleSwitch::new("Custom Stroke (style.stroke)")
                .start_on(shape.style.stroke.is_some())
                .full_width(true)
                .spawn(body, env);
            body.commands().entity(st).insert(EditorField::StrokeToggle);

            let sp = ColorPicker::new("Stroke Palette", init_stroke_oklch).spawn(body, env);
            body.commands().entity(sp).insert(EditorField::StrokePicker);

            let sw = spawn_editor_slider(
                body,
                env,
                "Stroke Width",
                8.0,
                f32::from(shape.style.stroke_width.unwrap_or(0)),
            );
            body.commands()
                .entity(sw)
                .insert(EditorField::StrokeWidthSlider);

            let sd = spawn_editor_slider(
                body,
                env,
                "Stroke Dash",
                10.0,
                f32::from(shape.style.stroke_dash.unwrap_or(0)),
            );
            body.commands()
                .entity(sd)
                .insert(EditorField::StrokeDashSlider);

            let br = spawn_editor_slider(
                body,
                env,
                "Border Radius",
                32.0,
                f32::from(shape.style.border_radius.unwrap_or(0)),
            );
            body.commands().entity(br).insert(EditorField::RadiusSlider);

            let sh_t = ToggleSwitch::new("Shadow (style.shadow)")
                .start_on(shape.style.shadow)
                .full_width(true)
                .spawn(body, env);
            body.commands()
                .entity(sh_t)
                .insert(EditorField::ShadowToggle);

            let td_t = ToggleSwitch::new("3D Box (rectangle / square only)")
                .start_on(shape.style.three_d)
                .full_width(true)
                .spawn(body, env);
            body.commands()
                .entity(td_t)
                .insert(EditorField::ThreeDToggle);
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

fn spawn_editor_slider(
    body: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    label: &str,
    max: f32,
    initial: f32,
) -> Entity {
    Slider::new(label)
        .min(0.0)
        .max(max)
        .initial_value(initial)
        .decimals(0)
        .with_label(true)
        .with_value_readout(true)
        .width(Val::Percent(100.0))
        .spawn(body, env)
}

fn spawn_editor_footer(win: &mut ChildSpawnerCommands, env: &VutEnvironment) {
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
            .spawn(footer, env);

        UiButton::solid("Save")
            .on_click(|cmds| cmds.trigger(SaveShapeEditorEvent))
            .spawn(footer, env);
    });
}
fn sync_editor_to_canvas_shape(
    mut commands: Commands,
    ed_q: Query<&ShapeEditorWindow>,
    fields_q: Query<(
        &EditorField,
        Option<&ImeInputBox>,
        Option<&ToggleSwitchState>,
        Option<&ColorPickerState>,
        Option<&SliderState>,
    )>,
    mut shapes: Query<(&mut CanvasShape, &Children)>,
    mut title_q: Query<&mut Text2d, With<ShapeTitleText>>,
) {
    let Ok(ed) = ed_q.single() else {
        return;
    };
    let Ok((mut shape, children)) = shapes.get_mut(ed.shape_entity) else {
        return;
    };

    let before = shape.clone();
    let mut fill_on = false;
    let mut fill_hex = None;
    let mut stroke_on = false;
    let mut stroke_hex = None;

    for (field, input, toggle, color, slider) in &fields_q {
        match field {
            EditorField::Label => {
                if let Some(b) = input {
                    let trimmed = b.value.replace(['\n', '\r'], "").trim().to_string();
                    if !trimmed.is_empty() {
                        shape.label = trimmed;
                    }
                }
            }
            EditorField::Icon => {
                if let Some(b) = input {
                    let trimmed = b.value.replace(['\n', '\r'], "").trim().to_string();
                    shape.icon = (!trimmed.is_empty()).then_some(trimmed);
                }
            }
            EditorField::FillToggle => fill_on = toggle.is_some_and(|t| t.is_on),
            EditorField::FillPicker => {
                fill_hex = color.map(|c| c.color.to_rgba().to_hex_string());
            }
            EditorField::StrokeToggle => stroke_on = toggle.is_some_and(|t| t.is_on),
            EditorField::StrokePicker => {
                stroke_hex = color.map(|c| c.color.to_rgba().to_hex_string());
            }
            EditorField::StrokeWidthSlider => {
                if let Some(s) = slider {
                    let v = s.current.round() as u8;
                    shape.style.stroke_width = (v > 0).then_some(v);
                }
            }
            EditorField::StrokeDashSlider => {
                if let Some(s) = slider {
                    let v = s.current.round() as u8;
                    shape.style.stroke_dash = (v > 0).then_some(v);
                }
            }
            EditorField::RadiusSlider => {
                if let Some(s) = slider {
                    let v = s.current.round() as u8;
                    shape.style.border_radius = (v > 0).then_some(v);
                }
            }
            EditorField::ShadowToggle => {
                shape.style.shadow = toggle.is_some_and(|t| t.is_on);
            }
            EditorField::ThreeDToggle => {
                shape.style.three_d = toggle.is_some_and(|t| t.is_on);
            }
        }
    }

    shape.style.fill = if fill_on { fill_hex } else { None };
    shape.style.stroke = if stroke_on { stroke_hex } else { None };
    let kind_copy = shape.kind.clone();
    shape.style.sanitize_for_kind(&kind_copy);

    let changed = shape.label != before.label
        || shape.kind != before.kind
        || shape.icon != before.icon
        || shape.style != before.style;

    if changed {
        for &child in children {
            if let Ok(mut t2d) = title_q.get_mut(child) {
                t2d.0 = shape.label.clone();
            }
        }
        commands.queue(sync_d2_code_in_world);
    }
}

fn on_save_shape_editor(
    _trigger: On<SaveShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<Entity, With<ShapeEditorWindow>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for win_ent in &ed_q {
        safe_despawn(&mut commands, win_ent);
    }
}

fn on_cancel_shape_editor(
    _trigger: On<CancelShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ShapeEditorWindow)>,
    mut shapes: Query<(&mut CanvasShape, &Children)>,
    mut title_q: Query<&mut Text2d, With<ShapeTitleText>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for (win_ent, ed) in &ed_q {
        if let Ok((mut shape, children)) = shapes.get_mut(ed.shape_entity) {
            *shape = ed.backup.clone();
            for &child in children {
                if let Ok(mut t2d) = title_q.get_mut(child) {
                    t2d.0 = shape.label.clone();
                }
            }
        }
        safe_despawn(&mut commands, win_ent);
    }
    commands.queue(sync_d2_code_in_world);
}

fn sync_d2_code_in_world(world: &mut World) {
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
        if state.code == new_code {
            return;
        }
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
}
