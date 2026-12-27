use crate::canvas::shape::{BasicShapeKind, ShapeKind};
use crate::ui::color;
// Reserve the step just below D2's 8–100 range for the theme default.
const AUTO_FONT: f32 = 7.;
#[derive(Component)]
struct FontSizeSlider;

mod basic;
mod class;
mod dimensions;
mod members;
mod sql_table;
mod systems;
mod text;
mod ui;

use bevy::prelude::*;

use crate::canvas::CanvasShape;
use crate::canvas::action::CanvasAction;
use crate::ui::dropdown::{DropdownPortal, close_all_dropdowns};
use crate::windows::safe_despawn;

use systems::{scroll_shape_editor_body, sync_editor_to_canvas_shape, sync_shape_editor_readouts};
use ui::on_open_shape_editor;

#[derive(Component)]
#[require(crate::windows::BlockingModal)]
pub struct ShapeEditorWindow {
    pub shape_entity: Entity,
}

#[derive(Component, Clone, Copy)]
pub(super) enum EditorField {
    Label,
    Icon,
    StrokeWidthSlider,
    StrokeDashSlider,
    RadiusSlider,
    ShadowToggle,
    ThreeDToggle,
}

#[derive(Component)]
pub(super) struct ShapeKindDropdownLabel;

#[derive(Component)]
pub(super) struct ShapeEditorScrollBody;

#[derive(Component)]
pub(super) struct ShapeEditorErrorText;

#[derive(Event)]
pub(super) struct SaveShapeEditorEvent;

#[derive(Event)]
pub(super) struct CancelShapeEditorEvent;

pub struct ShapeEditorPlugin;

impl Plugin for ShapeEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_open_shape_editor)
            .add_observer(on_save_shape_editor)
            .add_observer(on_cancel_shape_editor)
            .add_observer(
                |ev: On<crate::keyboard::Keyboard>,
                 modal: Query<(), With<ShapeEditorWindow>>,
                 mut commands: Commands| {
                    if modal.is_empty() {
                        return;
                    }
                    match *ev.event() {
                        crate::keyboard::Keyboard::Cancel => {
                            commands.trigger(CancelShapeEditorEvent)
                        }
                        crate::keyboard::Keyboard::Confirm => {
                            commands.trigger(SaveShapeEditorEvent)
                        }
                        _ => {}
                    }
                },
            )
            .add_observer(on_delete_shape_editor)
            .add_systems(
                Update,
                (
                    scroll_shape_editor_body,
                    text::sync_position_visibility,
                    sync_shape_editor_readouts,
                    sync_editor_to_canvas_shape,
                ),
            );
    }
}

// 1. 在 CancelShapeEditorEvent 下方新增事件
#[derive(Event)]
pub(super) struct DeleteShapeEditorEvent;

// 3. 在 on_cancel_shape_editor 下方新增處理函式
fn on_delete_shape_editor(
    _trigger: On<DeleteShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ShapeEditorWindow)>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);

    for (win_ent, ed) in &ed_q {
        let target = ed.shape_entity;
        commands.queue(CanvasAction::DeleteShape(target));
        commands.queue(move |world: &mut World| {
            if world.get::<CanvasShape>(target).is_none() {
                safe_despawn(&mut world.commands(), win_ent);
            }
        });
    }
}

fn contains_d2_var(value: &str) -> bool {
    value
        .find("${")
        .is_some_and(|start| value[start + 2..].contains('}'))
}

pub(super) fn validate_shape_for_save(shape: &CanvasShape) -> Result<(), &'static str> {
    if let ShapeKind::Basic(b) = &shape.kind
        && b.kind == BasicShapeKind::Image
    {
        let Some(url) = b.icon.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return Err("Shape type 'image' requires an SVG URL in Icon URL.");
        };
        if !contains_d2_var(url) {
            let path_part = url.split(['?', '#']).next().unwrap_or(url);
            if !path_part.to_ascii_lowercase().ends_with(".svg") {
                return Err("Icon URL must end with .svg when shape type is 'image'.");
            }
        }
    }
    Ok(())
}

fn on_save_shape_editor(
    _trigger: On<SaveShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ShapeEditorWindow)>,
    shapes: Query<&CanvasShape>,
    sizes: Query<(&dimensions::Axis, &crate::ime_input::ImeInputBox)>,
    colors: color::Fields,
    font_size: Query<&vut::SliderState, With<FontSizeSlider>>,
    draft: members::Draft,
    text: text::Inputs,
    mut node_queries: ParamSet<(
        Query<(&mut Text, &mut Node), With<ShapeEditorErrorText>>,
        Query<(&mut Node, &DropdownPortal)>,
    )>,
) {
    let Ok((win_ent, ed)) = ed_q.single() else {
        return;
    };

    if let Ok(shape) = shapes.get(ed.shape_entity) {
        let updated = validate_shape_for_save(shape)
            .map_err(str::to_owned)
            .and_then(|_| {
                if matches!(shape.kind, ShapeKind::Text(_)) {
                    text.read(shape).map(Some)
                } else {
                    draft.read(shape)
                }
            })
            .and_then(|updated| {
                let mut next = updated.unwrap_or_else(|| shape.clone());
                next.dimensions = dimensions::read(&sizes, &next.kind)?;
                systems::read_appearance(&mut next, &colors, &font_size).map_err(str::to_owned)?;
                Ok((next != *shape).then_some(next))
            });
        match updated {
            Ok(Some(next)) => commands.queue(CanvasAction::PreviewShape(ed.shape_entity, next)),
            Ok(None) => {}
            Err(msg) => {
                if let Ok((mut txt, mut node)) = node_queries.p0().single_mut() {
                    txt.0 = msg;
                    node.display = Display::Flex;
                }
                return;
            }
        }
    }

    close_all_dropdowns(&mut node_queries.p1(), None);
    commands.queue(CanvasAction::Save);
    safe_despawn(&mut commands, win_ent);
}

fn on_cancel_shape_editor(
    _trigger: On<CancelShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<Entity, With<ShapeEditorWindow>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for win_ent in &ed_q {
        commands.queue(CanvasAction::Cancel);
        safe_despawn(&mut commands, win_ent);
    }
}

#[test]
fn validate_shape_for_save_allows_var_icon_for_image() {
    let mut shape = CanvasShape::new("gg".into(), "gg".into(), ShapeKind::from_d2("image"));
    if let ShapeKind::Basic(b) = &mut shape.kind {
        b.icon = Some("${link}".into());
    }
    assert!(validate_shape_for_save(&shape).is_ok());

    if let ShapeKind::Basic(b) = &mut shape.kind {
        b.icon = Some("https://example.com/icon.png".into());
    }
    assert!(validate_shape_for_save(&shape).is_err());

    if let ShapeKind::Basic(b) = &mut shape.kind {
        b.icon = Some("https://icons.d2lang.com/icons/aws/compute/ec2.svg".into());
    }
    assert!(validate_shape_for_save(&shape).is_ok());
}
