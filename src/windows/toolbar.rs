pub mod layout;
pub mod tooltip;
pub mod vars;

use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::text::FontSize;
use vut::{HasModifier, VutEnvironment, Widget, docking::window::SubWindow};

use crate::canvas::shape::ShapeKind;
use crate::canvas::{CanvasToolMode, ShapeSpawnCounter};
use crate::ui::UiRootEntity;
use crate::ui::dropdown::{DropdownOpened, DropdownPortal, close_all_dropdowns};
use crate::windows::{
    AddShapeModalOverlay, ImportD2ModalOverlay, add_shape_modal::AddShapeDraft,
    spawn_add_shape_modal, spawn_import_d2_modal,
};
use tooltip::{
    GlobalTooltipBubble, ToolButtonTooltip, hide_global_tooltip, init_global_tooltip,
    update_global_tooltip,
};
use vars::spawn_vars_controls;

#[derive(Component)]
pub struct ToolbarWindow;

#[derive(Component)]
pub struct ConnectToolBtn;

#[derive(Event)]
pub struct ToggleToolbarWindow;

pub struct ToolbarPlugin;

impl Plugin for ToolbarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AddShapeDraft>()
            .add_systems(Startup, (init_toolbar_window, init_global_tooltip))
            .add_systems(
                Update,
                (
                    update_global_tooltip,
                    sync_connect_tool_btn_visual,
                    sync_settings,
                    layout::sync_controls,
                ),
            )
            .add_observer(on_toggle_toolbar_window)
            .add_observer(
                |_: On<DropdownOpened>,
                 mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>| {
                    hide_global_tooltip(&mut tip_q);
                },
            );
    }
}

fn init_toolbar_window(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    let env = VutEnvironment::default();
    let drag_boundary = ui_root.0;

    commands.entity(drag_boundary).with_children(|root| {
        spawn_toolbar_window(root, &env, drag_boundary);
    });
}

pub fn spawn_toolbar_window(
    root: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    drag_boundary: Entity,
) {
    let entity = SubWindow::new("Toolbar", drag_boundary)
        .frosted(true)
        .state_key("win_toolbar")
        .absolute()
        .left(Val::Px(24.0))
        .top(Val::Px(76.0))
        .width(Val::Px(960.0))
        .height(Val::Px(92.0))
        .flex_grow(0.0)
        .spawn(root, env);

    root.commands()
        .entity(entity)
        .insert((ZIndex(10), ToolbarWindow))
        .with_children(|win| {
            win.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                right: Val::Px(10.0),
                top: Val::Px(42.0),
                height: Val::Px(40.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|row| {
                spawn_icon_tool_button(row, "In", "Import D2 Source Code")
                    .observe(on_import_d2_click);

                spawn_icon_tool_button(row, "+", "Add Shape").observe(on_add_shape_click);

                spawn_icon_tool_button(
                    row,
                    "↗",
                    "Connect Shapes (Click in sequence, Esc / Right-Click to finish)",
                )
                .insert(ConnectToolBtn)
                .observe(on_connect_tool_click);

                spawn_icon_tool_button(row, "×", "Delete (Coming soon)").observe(
                    |mut click: On<PointerClick>| {
                        click.propagate(false);
                        info!("Clicked Delete tool");
                    },
                );

                for (label, tip, redo) in [
                    ("Undo", "Undo (Ctrl/Cmd + Z)", false),
                    ("Redo", "Redo (Ctrl/Cmd + Shift + Z)", true),
                ] {
                    spawn_text_tool_button(row, label, tip).observe(
                        move |mut click: On<PointerClick>,
                              mut commands: Commands,
                              modal: crate::windows::ActiveModalGuard| {
                            click.propagate(false);
                            if !modal.is_any_open() && click.button == PointerButton::Primary {
                                use crate::canvas::action::CanvasAction;
                                commands.queue(if redo {
                                    CanvasAction::Redo
                                } else {
                                    CanvasAction::Undo
                                });
                            }
                        },
                    );
                }

                // 分隔線
                row.spawn((
                    Node {
                        width: Val::Px(1.0),
                        height: Val::Px(22.0),
                        margin: UiRect::horizontal(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                ));

                layout::spawn_controls(row, env, None, default());
                spawn_vars_controls(row, env);
            });
        });
}
pub(super) fn spawn_icon_tool_button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    icon_symbol: &str,
    tooltip_text: &'static str,
) -> EntityCommands<'a> {
    let mut cmd = parent.spawn((
        ToolButtonTooltip {
            text: tooltip_text,
            hovered: false,
            timer: 0.0,
        },
        Node {
            width: Val::Px(36.0),
            height: Val::Px(36.0),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
        BackgroundColor(Color::srgb(0.16, 0.18, 0.22)),
    ));

    cmd.with_children(|btn| {
        btn.spawn((
            Text::new(icon_symbol),
            TextFont {
                font_size: FontSize::Px(20.0),
                ..default()
            },
            TextColor(Color::WHITE),
            Pickable::IGNORE,
        ));
    })
    .observe(on_tool_btn_hover)
    .observe(on_tool_btn_unhover);

    cmd
}

pub(super) fn spawn_text_tool_button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    initial_label: &str,
    tooltip_text: &'static str,
) -> EntityCommands<'a> {
    let mut cmd = parent.spawn((
        ToolButtonTooltip {
            text: tooltip_text,
            hovered: false,
            timer: 0.0,
        },
        Node {
            height: Val::Px(36.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(0.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
        BackgroundColor(Color::srgb(0.16, 0.18, 0.22)),
    ));

    cmd.with_children(|btn| {
        btn.spawn((
            Text::new(initial_label),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(Color::WHITE),
            Pickable::IGNORE,
        ));
    })
    .observe(on_tool_btn_hover)
    .observe(on_tool_btn_unhover);

    cmd
}

fn on_connect_tool_click(
    mut click: On<PointerClick>,
    mut mode: ResMut<CanvasToolMode>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    click.propagate(false);
    hide_global_tooltip(&mut tip_q);
    close_all_dropdowns(&mut portal_q, None);

    *mode = match *mode {
        CanvasToolMode::ConnectArrow(_) => CanvasToolMode::SelectAndDrag,
        CanvasToolMode::SelectAndDrag => CanvasToolMode::ConnectArrow(Vec::new()),
    };
}

fn sync_connect_tool_btn_visual(
    mode: Res<CanvasToolMode>,
    mut btn_q: Query<
        (&ToolButtonTooltip, &mut BackgroundColor, &mut BorderColor),
        With<ConnectToolBtn>,
    >,
) {
    if !mode.is_changed() {
        return;
    }

    let is_active = matches!(*mode, CanvasToolMode::ConnectArrow(_));
    for (tooltip, mut bg, mut border) in &mut btn_q {
        if is_active {
            bg.0 = Color::srgba(0.22, 0.55, 0.96, 0.42);
            *border = BorderColor::all(Color::srgb(0.40, 0.75, 1.0));
        } else if tooltip.hovered {
            bg.0 = Color::srgb(0.22, 0.25, 0.31);
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.40));
        } else {
            bg.0 = Color::srgb(0.16, 0.18, 0.22);
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22));
        }
    }
}

fn on_tool_btn_hover(
    hover: On<PointerOver>,
    mode: Res<CanvasToolMode>,
    mut btn_q: Query<(
        &mut ToolButtonTooltip,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&ConnectToolBtn>,
    )>,
) {
    if let Ok((mut tooltip, mut bg, mut border, is_connect_btn)) = btn_q.get_mut(hover.entity) {
        tooltip.hovered = true;
        tooltip.timer = 0.0;
        let is_active_connect =
            is_connect_btn.is_some() && matches!(*mode, CanvasToolMode::ConnectArrow(_));
        if !is_active_connect {
            bg.0 = Color::srgb(0.22, 0.25, 0.31);
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.40));
        }
    }
}

fn on_tool_btn_unhover(
    unhover: On<PointerOut>,
    mode: Res<CanvasToolMode>,
    mut btn_q: Query<(
        &mut ToolButtonTooltip,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&ConnectToolBtn>,
    )>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
) {
    if let Ok((mut tooltip, mut bg, mut border, is_connect_btn)) = btn_q.get_mut(unhover.entity) {
        tooltip.hovered = false;
        tooltip.timer = 0.0;
        let is_active_connect =
            is_connect_btn.is_some() && matches!(*mode, CanvasToolMode::ConnectArrow(_));
        if !is_active_connect {
            bg.0 = Color::srgb(0.16, 0.18, 0.22);
            *border = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22));
        }
    }
    hide_global_tooltip(&mut tip_q);
}

fn on_add_shape_click(
    mut click: On<PointerClick>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    existing_modal: Query<Entity, With<AddShapeModalOverlay>>,
    counter: Res<ShapeSpawnCounter>,
    draft: Res<AddShapeDraft>,
    mut mode: ResMut<CanvasToolMode>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    click.propagate(false);
    *mode = CanvasToolMode::SelectAndDrag;
    hide_global_tooltip(&mut tip_q);
    close_all_dropdowns(&mut portal_q, None);
    if !existing_modal.is_empty() {
        return;
    }

    let default_name = format!("Shape {}", counter.0 + 4);
    spawn_add_shape_modal(&mut commands, ui_root.0, default_name, &draft);
}

fn on_import_d2_click(
    mut click: On<PointerClick>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    existing_modal: Query<Entity, With<ImportD2ModalOverlay>>,
    mut mode: ResMut<CanvasToolMode>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    click.propagate(false);
    *mode = CanvasToolMode::SelectAndDrag;
    hide_global_tooltip(&mut tip_q);
    close_all_dropdowns(&mut portal_q, None);
    if !existing_modal.is_empty() {
        return;
    }

    spawn_import_d2_modal(&mut commands, ui_root.0);
}

fn on_toggle_toolbar_window(
    _trigger: On<ToggleToolbarWindow>,
    mut commands: Commands,
    win_q: Query<Entity, With<ToolbarWindow>>,
    ui_root: Res<UiRootEntity>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    hide_global_tooltip(&mut tip_q);
    close_all_dropdowns(&mut portal_q, None);

    if let Ok(win_entity) = win_q.single() {
        commands.entity(win_entity).despawn();
    } else {
        let env = VutEnvironment::default();
        commands.entity(ui_root.0).with_children(|root| {
            spawn_toolbar_window(root, &env, ui_root.0);
        });
    }
}

fn sync_settings(
    layouts: Query<&crate::canvas::LayoutSettings>,
    shapes: Query<&crate::canvas::CanvasShape>,
    configs: Query<&crate::canvas::CanvasVars>,
    labels: Query<(Entity, &layout::LayoutLabel)>,
    theme: Query<Entity, With<vars::ToolbarThemeLabel>>,
    engine: Query<Entity, With<vars::ToolbarEngineLabel>>,
    sketch: Query<&Children, With<vars::VarsSketchBtn>>,
    mut texts: Query<&mut Text>,
) {
    let root = layouts.single().copied().unwrap_or_default();
    let config = configs.single().ok();
    let value = |key| config.and_then(|v| v.get_d2_config(key));
    let mut update = |entity: Entity, label: &str| {
        if let Ok(mut text) = texts.get_mut(entity)
            && text.0 != label
        {
            text.0 = label.into();
        }
    };
    for (e, label) in &labels {
        let settings = if let Some(target) = label.target {
            let Ok(shape) = shapes.get(target) else {
                continue;
            };
            let ShapeKind::Basic(b) = &shape.kind else {
                continue;
            };
            b.layout
        } else {
            root
        };
        update(e, &label.text(settings));
    }
    for e in &theme {
        update(e, &format!("Theme: {}", value("theme-id").unwrap_or("0")));
    }
    for e in &engine {
        update(
            e,
            &format!("Engine: {}", value("layout-engine").unwrap_or("dagre")),
        );
    }
    for children in &sketch {
        for &e in children {
            update(
                e,
                if value("sketch") == Some("true") {
                    "Sketch: on"
                } else {
                    "Sketch: off"
                },
            );
        }
    }
}
