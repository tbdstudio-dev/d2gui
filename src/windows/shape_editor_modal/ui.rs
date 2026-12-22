use super::ShapeEditorErrorText;
use crate::canvas::shape::structured_kind;
use crate::canvas::{CanvasShape, OpenShapeEditorEvent};
use crate::ime_input::spawn_ime_input;
use crate::ui::UiRootEntity;
use crate::ui::dropdown::{spawn_dropdown, spawn_dropdown_option};
use crate::windows::safe_despawn;
use bevy::picking::events::PointerDrag;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use vut::{
    BodyText, ColorPicker, GlassSurface, HasModifier, Slider, ThemedStyle, ToggleSwitch, UiButton,
    VutEnvironment, Widget,
};
use vut_core::{OklchColor, TextRole};

use super::{
    CancelShapeEditorEvent, DeleteShapeEditorEvent, EditorField, SHAPE_KINDS, SaveShapeEditorEvent,
    ShapeEditorScrollBody, ShapeEditorWindow, ShapeKindDropdownLabel,
};

pub(super) fn on_open_shape_editor(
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

    let specialized = structured_kind(&shape.kind);
    let win_w = if specialized.is_some() {
        window_q
            .single()
            .map(|win| (win.width() - 32.).clamp(340., 680.))
            .unwrap_or(680.)
    } else {
        420.0
    };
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
            ZIndex(300),
        ))
        .with_children(|win| {
            spawn_editor_header(
                win,
                &env,
                &format!("Edit {} · {}", specialized.unwrap_or("Shape"), shape.id),
            );
            if specialized.is_some() {
                super::members::spawn(win, &env, shape, max_win_h);
            } else {
                spawn_editor_body(win, &env, shape);
            }
            spawn_editor_footer(win, &env);
        });
    });
}

fn spawn_editor_header(win: &mut ChildSpawnerCommands, env: &VutEnvironment, title: &str) {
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
            Text::new(title),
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
                        spawn_dropdown_option(
                            menu,
                            structured_kind(kind).unwrap_or(kind),
                            move |cmds| {
                                cmds.queue(move |world: &mut World| {
                                    let target = world
                                        .query::<&ShapeEditorWindow>()
                                        .iter(world)
                                        .next()
                                        .map(|w| w.shape_entity);
                                    if let Some(ent) = target {
                                        if let Some(mut sh) = world.get::<CanvasShape>(ent).cloned()
                                        {
                                            sh.kind = kind.to_string();
                                            sh.style.sanitize_for_kind(kind);
                                            let specialized = structured_kind(kind).is_some();
                                            if specialized {
                                                sh.size = crate::canvas::shape::STRUCTURED_SIZE;
                                                sh.icon = None;
                                            }
                                            crate::canvas::action::CanvasAction::PreviewShape(
                                                ent, sh,
                                            )
                                            .apply(world);
                                            if specialized {
                                                world.commands().trigger(OpenShapeEditorEvent(ent));
                                            }
                                        }
                                    }
                                    if let Some(mut txt) = world
                                        .query_filtered::<&mut Text, With<ShapeKindDropdownLabel>>()
                                        .iter_mut(world)
                                        .next()
                                    {
                                        txt.0 = structured_kind(kind).unwrap_or(kind).to_string();
                                    }
                                });
                            },
                        );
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
    win.spawn((
        ShapeEditorErrorText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.35, 0.35)),
        Node {
            display: Display::None,
            width: Val::Percent(100.0),
            flex_shrink: 0.0,
            ..default()
        },
    ));

    win.spawn(Node {
        width: Val::Percent(100.0),
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|footer| {
        UiButton::ghost("Delete")
            .on_click(|cmds| cmds.trigger(DeleteShapeEditorEvent))
            .spawn(footer, env);

        footer
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|right| {
                UiButton::outline("Cancel")
                    .on_click(|cmds| cmds.trigger(CancelShapeEditorEvent))
                    .spawn(right, env);

                UiButton::solid("Save")
                    .on_click(|cmds| cmds.trigger(SaveShapeEditorEvent))
                    .spawn(right, env);
            });
    });
}
