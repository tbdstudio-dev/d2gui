use super::ShapeEditorErrorText;
use super::ShapeKind;
use crate::canvas::{CanvasShape, OpenShapeEditorEvent};
use crate::ui::UiRootEntity;
use crate::ui::color::{self, Paint};
use crate::windows::safe_despawn;
use bevy::picking::events::PointerDrag;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use vut::{GlassSurface, HasModifier, Slider, ThemedStyle, UiButton, VutEnvironment, Widget};
use vut_core::TextRole;

use super::{
    CancelShapeEditorEvent, DeleteShapeEditorEvent, SaveShapeEditorEvent, ShapeEditorWindow,
};

pub(super) fn on_open_shape_editor(
    trigger: On<OpenShapeEditorEvent>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    existing_q: Query<Entity, With<ShapeEditorWindow>>,
    shapes: Query<&CanvasShape, Without<crate::canvas::action::boards::InheritedBoard>>,
) {
    for ent in &existing_q {
        safe_despawn(&mut commands, ent);
    }

    let shape_ent = trigger.0;
    let Ok(shape) = shapes.get(shape_ent) else {
        return;
    };

    let env = VutEnvironment::default();

    let mut choices = crate::canvas::container::eligible(shape, shapes.iter())
        .into_iter()
        .map(|s| {
            let label = if s.label == s.id || s.label.trim().is_empty() {
                s.id.clone()
            } else {
                format!("{} ({})", s.label, s.id)
            };
            (Some(s.id.clone()), label)
        })
        .collect::<Vec<_>>();
    choices.sort_by(|a, b| a.1.cmp(&b.1));
    choices.insert(0, (None, "None".to_owned()));
    let selected = choices
        .iter()
        .find(|(key, _)| key == &shape.parent_id)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| "None".into());
    let specialized = shape.kind.title();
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
            if choices.len() > 1 {
                parent_dropdown(win, &env, shape_ent, choices, selected);
            }
            super::dimensions::spawn(win, &env, shape.dimensions);
            if !matches!(shape.kind, ShapeKind::Basic(_)) {
                spawn_font(win, &env, shape);
            }
            match &shape.kind {
                ShapeKind::Basic(b) => {
                    super::basic::spawn(win, &env, shape, b, shape.is_container(), shape_ent)
                }
                ShapeKind::Text(t) => super::text::spawn(win, &env, shape, t, max_win_h),
                ShapeKind::Class(c) => super::class::spawn(win, &env, &shape.label, c, max_win_h),
                ShapeKind::SqlTable(t) => {
                    super::sql_table::spawn(win, &env, &shape.label, t, max_win_h)
                }
            }
            spawn_editor_footer(win, &env);
        });
    });
}

pub(super) fn spawn_font(
    parent: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    shape: &CanvasShape,
) {
    let slider = Slider::new("Font size")
        .min(super::AUTO_FONT)
        .max(100.)
        .initial_value(shape.font.size.map(f32::from).unwrap_or(super::AUTO_FONT))
        .decimals(0)
        .with_label(true)
        .with_value_readout(true)
        .width(Val::Percent(100.))
        .spawn(parent, env);
    parent
        .commands()
        .entity(slider)
        .insert(super::FontSizeSlider);
    color::spawn(parent, Paint::Font, shape.font.color.as_deref());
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

#[derive(Component)]
struct ParentLabel;

fn parent_dropdown(
    win: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    entity: Entity,
    choices: Vec<(Option<String>, String)>,
    selected: String,
) {
    use crate::ui::dropdown::{spawn_dropdown, spawn_dropdown_option};
    use vut::BodyText;
    BodyText::muted("Parent Container").spawn(win, env);
    spawn_dropdown(
        win,
        env,
        selected,
        360.,
        360.,
        Some(210.),
        ParentLabel,
        move |menu| {
            for (key, label) in choices {
                let caption = label.clone();
                spawn_dropdown_option(menu, &label, move |cmds| {
                    cmds.queue(crate::canvas::action::CanvasAction::SetParent(
                        entity,
                        key.clone(),
                    ));
                    let caption = caption.clone();
                    let expected = key.clone();
                    cmds.queue(move |world: &mut World| {
                        if world
                            .get::<CanvasShape>(entity)
                            .is_none_or(|shape| shape.parent_id != expected)
                        {
                            return;
                        }
                        if let Ok(mut text) = world
                            .query_filtered::<&mut Text, With<ParentLabel>>()
                            .single_mut(world)
                        {
                            text.0 = caption;
                        }
                    });
                });
            }
        },
    );
}
