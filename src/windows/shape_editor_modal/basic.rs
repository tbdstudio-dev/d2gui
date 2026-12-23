use crate::canvas::shape::{BasicShape, ShapeKind, kind_label};
use crate::canvas::{CanvasShape, OpenShapeEditorEvent};
use crate::ime_input::spawn_ime_input;
use crate::ui::dropdown::spawn_dropdown;
use crate::windows::shape_picker::spawn_shape_options;
use bevy::prelude::*;
use vut::{BodyText, ColorPicker, HasModifier, Slider, ToggleSwitch, VutEnvironment, Widget};
use vut_core::OklchColor;

use super::{EditorField, ShapeEditorScrollBody, ShapeEditorWindow, ShapeKindDropdownLabel};
pub(super) fn parse_hex_to_oklch(hex: Option<&str>, fallback: OklchColor) -> OklchColor {
    let Some(raw) = hex else {
        return fallback;
    };
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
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
pub(super) fn spawn(
    win: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    label: &str,
    shape: &BasicShape,
    container: bool,
    entity: Entity,
) {
    let initial_label = label.to_owned();
    let initial_icon = shape.icon.clone().unwrap_or_default();
    let initial_kind = shape.kind.as_d2().to_owned();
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

            if container || shape.layout.explicit().is_some() {
                body.spawn(Node {
                    column_gap: Val::Px(6.),
                    ..default()
                })
                .with_children(|row| {
                    crate::windows::toolbar::layout::spawn_controls(
                        row,
                        env,
                        Some(entity),
                        shape.layout,
                    );
                });
            }
            BodyText::muted("Shape Type").spawn(body, env);
            spawn_dropdown(
                body,
                env,
                initial_kind,
                360.0,
                360.0,
                Some(340.),
                ShapeKindDropdownLabel,
                move |menu| {
                    spawn_shape_options(menu, container, |cmds, kind| {
                        cmds.queue(move |world: &mut World| {
                            let target = world
                                .query::<&ShapeEditorWindow>()
                                .iter(world)
                                .next()
                                .map(|w| w.shape_entity);
                            if let Some(ent) = target {
                                if let Some(mut sh) = world.get::<CanvasShape>(ent).cloned() {
                                    let next = ShapeKind::from_d2(kind);
                                    let specialized = next.title().is_some();
                                    match (&mut sh.kind, next) {
                                        (ShapeKind::Basic(current), ShapeKind::Basic(next)) => {
                                            current.kind = next.kind;
                                            if matches!(
                                                current.kind,
                                                super::BasicShapeKind::Circle
                                                    | super::BasicShapeKind::Square
                                            ) && sh.dimensions.width.is_some()
                                                && sh.dimensions.width != sh.dimensions.height
                                            {
                                                sh.dimensions.height = None;
                                            }
                                            current.style.sanitize_for_kind(&current.kind);
                                        }
                                        (_, next) => {
                                            sh.kind = next;
                                            sh.size = crate::canvas::shape::STRUCTURED_SIZE;
                                        }
                                    }
                                    crate::canvas::action::CanvasAction::PreviewShape(ent, sh)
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
                                txt.0 = kind_label(kind).to_string();
                            }
                        });
                    })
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
