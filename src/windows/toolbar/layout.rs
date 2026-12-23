use crate::canvas::{
    CanvasShape, D2Direction, D2Layout, LayoutSettings, action::CanvasAction, shape::ShapeKind,
};
use crate::ui::dropdown::{spawn_dropdown, spawn_dropdown_option, spawn_dropdown_with_trigger};
use bevy::prelude::*;
use vut::VutEnvironment;

#[derive(Component)]
pub(super) struct LayoutLabel {
    pub target: Option<Entity>,
    pub(super) direction: bool,
}
impl LayoutLabel {
    pub fn text(&self, settings: LayoutSettings) -> String {
        if self.direction {
            format!(
                "Direction: {}",
                settings
                    .direction
                    .map(D2Direction::as_d2)
                    .unwrap_or("default")
            )
        } else {
            format!(
                "Layout: {}",
                settings.layout.map(D2Layout::as_d2).unwrap_or("default")
            )
        }
    }
}

pub(crate) fn spawn_controls(
    row: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    target: Option<Entity>,
    settings: LayoutSettings,
) {
    for direction in [false, true] {
        let marker = LayoutLabel { target, direction };
        let width = if direction { 152. } else { 174. };
        let build = move |menu: &mut ChildSpawnerCommands| {
            if direction {
                option(menu, target, "Default", |s| s.direction = None);
                for &value in D2Direction::ALL {
                    option(menu, target, value.as_d2(), move |s| {
                        s.direction = Some(value)
                    });
                }
            } else {
                option(menu, target, "Default", |s| s.layout = None);
                for &value in D2Layout::ALL {
                    option(menu, target, value.as_d2(), move |s| s.layout = Some(value));
                }
            }
        };
        let label = marker.text(settings);
        let anchor = if target.is_none() {
            let svg = if direction {
                icon!("move-right")
            } else {
                icon!("layout-dashboard")
            };
            spawn_dropdown_with_trigger(
                row,
                env,
                super::IconTrigger { svg, label, marker },
                width,
                None,
                build,
            )
        } else {
            spawn_dropdown(row, env, label, width, width, None, marker, build)
        };
        row.commands()
            .entity(anchor)
            .insert(LayoutControl { target, direction });
    }
}

#[derive(Component)]
pub(super) struct LayoutControl {
    target: Option<Entity>,
    direction: bool,
}

pub(super) fn sync_controls(
    root: Query<&LayoutSettings>,
    shapes: Query<&CanvasShape>,
    mut controls: Query<(&LayoutControl, &mut Node)>,
) {
    let root_sequence = root.single().is_ok_and(|s| s.sequence());
    for (control, mut node) in &mut controls {
        let mut hidden = root_sequence && (control.target.is_some() || control.direction);
        if let Some(target) = control.target
            && let Ok(shape) = shapes.get(target)
        {
            let mut current = Some(shape);
            let mut check = control.direction;
            while let Some(s) = current {
                if check && matches!(&s.kind, ShapeKind::Basic(b) if b.layout.sequence()) {
                    hidden = true;
                    break;
                }
                check = true;
                current = s
                    .parent_id
                    .as_ref()
                    .and_then(|id| shapes.iter().find(|s| &s.id == id));
            }
        }
        let display = if hidden { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
}

fn option(
    menu: &mut ChildSpawnerCommands,
    target: Option<Entity>,
    label: &str,
    change: impl Fn(&mut LayoutSettings) + Copy + Send + Sync + 'static,
) {
    spawn_dropdown_option(menu, label, move |cmds| {
        cmds.queue(move |world: &mut World| {
            if let Some(entity) = target {
                let Some(mut shape) = world.get::<CanvasShape>(entity).cloned() else {
                    return;
                };
                let ShapeKind::Basic(b) = &mut shape.kind else {
                    return;
                };
                change(&mut b.layout);
                CanvasAction::PreviewShape(entity, shape).apply(world);
            } else {
                let mut settings = world
                    .query::<&LayoutSettings>()
                    .single(world)
                    .copied()
                    .unwrap_or_default();
                change(&mut settings);
                CanvasAction::Layout(settings).apply(world);
            }
        });
    });
}
