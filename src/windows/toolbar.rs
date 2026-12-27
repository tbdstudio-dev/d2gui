macro_rules! icon {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/windows/toolbar/icons/",
            $name,
            ".svg"
        ))
    };
}

pub mod layout;
pub mod tooltip;
pub mod vars;

use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::prelude::*;
use vut::SvgIcon;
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

#[derive(Component)]
pub struct ToolbarWindow;

#[derive(Component)]
pub struct ConnectToolBtn;

#[derive(Component)]
struct DeleteToolBtn;

#[derive(Component)]
enum ToolCursor {
    Connect,
    Delete,
}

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
                    sync_tool_visuals,
                    move_tool_cursor.after(crate::canvas::arrow::detect_arrow_click),
                    sync_settings,
                    layout::sync_controls,
                ),
            )
            .add_observer(on_toggle_toolbar_window)
            .add_observer(on_toolbar_keyboard)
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
        for (cursor, svg, color) in [
            (
                ToolCursor::Connect,
                icon!("workflow"),
                Color::srgb(0.12, 0.40, 0.83),
            ),
            (
                ToolCursor::Delete,
                icon!("trash-2"),
                Color::srgb(0.78, 0.10, 0.15),
            ),
        ] {
            root.spawn((
                cursor,
                Pickable::IGNORE,
                Visibility::Hidden,
                GlobalZIndex(600),
                BackgroundColor(color),
                Node {
                    position_type: PositionType::Absolute,
                    padding: UiRect::all(Val::Px(4.)),
                    border_radius: BorderRadius::all(Val::Px(6.)),
                    ..default()
                },
            ))
            .with_children(|badge| {
                let icon = SvgIcon::new(svg, 16.)
                    .color(Color::WHITE)
                    .spawn(badge, &env);
                badge.commands().entity(icon).insert(Pickable::IGNORE);
            });
        }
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
        .width(Val::Px(496.0))
        .height(Val::Px(104.0))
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
                top: Val::Px(54.0),
                height: Val::Px(40.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|row| {
                tool_group(row, "File", |row| {
                    spawn_icon_tool_button(
                        row,
                        env,
                        icon!("file-input"),
                        "Import D2 Source Code (I)",
                    )
                    .observe(on_import_d2_click);
                });
                tool_group(row, "Mode", |row| {
                    spawn_icon_tool_button(
                        row,
                        env,
                        icon!("workflow"),
                        "Connect Shapes (C) — Click in sequence, Esc / Right-Click to finish",
                    )
                    .insert(ConnectToolBtn)
                    .observe(on_tool_click);

                    spawn_icon_tool_button(
                        row,
                        env,
                        icon!("trash-2"),
                        "Delete shapes, connections or variable cards (D / Esc to exit)",
                    )
                    .insert(DeleteToolBtn)
                    .observe(on_tool_click);
                });
                tool_group(row, "Edit", |row| {
                    spawn_icon_tool_button(row, env, icon!("square-plus"), "Add Shape (A)")
                        .observe(on_add_shape_click);

                    for (label, tip, redo) in [
                        (icon!("undo-2"), "Undo (Ctrl/Cmd + Z)", false),
                        (icon!("redo-2"), "Redo (Ctrl/Cmd + Shift + Z)", true),
                    ] {
                        spawn_icon_tool_button(row, env, label, tip).observe(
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
                });
                tool_group(row, "Layout", |row| {
                    layout::spawn_controls(row, env, None, default());
                    vars::spawn_engine_control(row, env);
                });
                tool_group(row, "Style", |row| vars::spawn_style_controls(row, env));
            });
        });
}

fn tool_group(
    row: &mut ChildSpawnerCommands,
    title: &'static str,
    buttons: impl FnOnce(&mut ChildSpawnerCommands),
) {
    row.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(5.),
        flex_shrink: 0.,
        ..default()
    })
    .with_children(|group| {
        // Let the visible buttons determine the width, even when Direction is hidden.
        group
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::ZERO,
                    right: Val::ZERO,
                    top: Val::Px(-18.),
                    height: Val::Px(14.),
                    column_gap: Val::Px(4.),
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|header| {
                let rule = || {
                    (
                        Node {
                            height: Val::Px(1.),
                            flex_grow: 1.,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.68, 0.78, 0.92, 0.32)),
                        Pickable::IGNORE,
                    )
                };
                header.spawn(rule());
                header.spawn((
                    Text::new(title),
                    TextFont {
                        font_size: bevy::text::FontSize::Px(11.),
                        ..default()
                    },
                    TextLayout::no_wrap(),
                    TextColor(Color::srgb(0.72, 0.79, 0.89)),
                    Pickable::IGNORE,
                ));
                header.spawn(rule());
            });
        buttons(group);
    });
}

pub(super) fn spawn_icon_tool_button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    env: &VutEnvironment,
    svg: &'static str,
    tooltip_text: &str,
) -> EntityCommands<'a> {
    let mut cmd = parent.spawn((
        ToolButtonTooltip {
            text: tooltip_text.into(),
            hovered: false,
            timer: 0.0,
        },
        Node {
            flex_shrink: 0.,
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
        SvgIcon::new(svg, 20.)
            .color(Color::WHITE)
            .label(tooltip_text)
            .spawn(btn, env);
    })
    .observe(on_tool_btn_hover)
    .observe(on_tool_btn_unhover);
    cmd
}

struct IconTrigger<M> {
    svg: &'static str,
    label: String,
    marker: M,
}
impl<M: Bundle> Widget for IconTrigger<M> {
    fn spawn(self, parent: &mut ChildSpawnerCommands, env: &VutEnvironment) -> Entity {
        spawn_icon_tool_button(parent, env, self.svg, &self.label)
            .insert((crate::ui::dropdown::DropdownTrigger, self.marker))
            .id()
    }
}

fn on_tool_click(
    mut click: On<PointerClick>,
    delete: Query<(), With<DeleteToolBtn>>,
    modal: crate::windows::ActiveModalGuard,
    mut mode: ResMut<CanvasToolMode>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    if click.button != PointerButton::Primary || modal.is_any_open() {
        return;
    }
    click.propagate(false);
    hide_global_tooltip(&mut tip_q);
    close_all_dropdowns(&mut portal_q, None);

    *mode = match (delete.contains(click.entity), &*mode) {
        (true, CanvasToolMode::Delete) | (false, CanvasToolMode::ConnectArrow(_)) => {
            CanvasToolMode::SelectAndDrag
        }
        (true, _) => CanvasToolMode::Delete,
        (false, _) => CanvasToolMode::ConnectArrow(Vec::new()),
    };
}

fn on_toolbar_keyboard(
    ev: On<crate::keyboard::Keyboard>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    mut mode: ResMut<CanvasToolMode>,
    mut draft: ResMut<AddShapeDraft>,
    counter: Res<ShapeSpawnCounter>,
    root_layout: Query<&crate::canvas::LayoutSettings>,
    vars_q: Query<&crate::canvas::CanvasVars>,
    existing_add: Query<(), With<AddShapeModalOverlay>>,
    existing_import: Query<(), With<ImportD2ModalOverlay>>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    use crate::canvas::{D2Direction, D2Layout, D2LayoutEngine, LayoutSettings, action::CanvasAction};
    use crate::keyboard::Keyboard;

    match *ev.event() {
        Keyboard::ImportD2 => {
            hide_global_tooltip(&mut tip_q);
            close_all_dropdowns(&mut portal_q, None);
            if existing_import.is_empty() {
                spawn_import_d2_modal(&mut commands, ui_root.0);
            }
        }
        Keyboard::ConnectMode => {
            hide_global_tooltip(&mut tip_q);
            close_all_dropdowns(&mut portal_q, None);
            *mode = if matches!(*mode, CanvasToolMode::ConnectArrow(_)) {
                CanvasToolMode::SelectAndDrag
            } else {
                CanvasToolMode::ConnectArrow(Vec::new())
            };
        }
        Keyboard::DeleteMode => {
            hide_global_tooltip(&mut tip_q);
            close_all_dropdowns(&mut portal_q, None);
            *mode = if *mode == CanvasToolMode::Delete {
                CanvasToolMode::SelectAndDrag
            } else {
                CanvasToolMode::Delete
            };
        }
        Keyboard::AddShape => {
            hide_global_tooltip(&mut tip_q);
            close_all_dropdowns(&mut portal_q, None);
            if existing_add.is_empty() {
                draft.kind = "rectangle";
                spawn_add_shape_modal(
                    &mut commands,
                    ui_root.0,
                    format!("Shape {}", counter.0 + 1),
                    &draft,
                );
            }
        }
        Keyboard::CycleLayout => {
            let mut settings = root_layout.single().copied().unwrap_or_default();
            let options = [
                None,
                Some(D2Layout::Hierarchical),
                Some(D2Layout::Grid),
                Some(D2Layout::Sequence),
            ];
            let idx = options
                .iter()
                .position(|&o| o == settings.layout)
                .unwrap_or(0);
            settings.layout = options[(idx + 1) % options.len()];
            commands.queue(CanvasAction::Layout(settings));
        }
        Keyboard::CycleDirection => {
            let mut settings = root_layout.single().copied().unwrap_or_default();
            if settings.sequence() {
                return;
            }
            let options = [
                None,
                Some(D2Direction::Down),
                Some(D2Direction::Right),
                Some(D2Direction::Up),
                Some(D2Direction::Left),
            ];
            let idx = options
                .iter()
                .position(|&o| o == settings.direction)
                .unwrap_or(0);
            settings.direction = options[(idx + 1) % options.len()];
            commands.queue(CanvasAction::Layout(LayoutSettings { ..settings }));
        }
        Keyboard::CycleEngine => {
            let current = vars_q
                .iter()
                .next()
                .and_then(|v| v.get_d2_config("layout-engine"));
            let options = [
                None,
                Some(D2LayoutEngine::Dagre),
                Some(D2LayoutEngine::Elk),
                Some(D2LayoutEngine::Tala),
            ];
            let idx = options
                .iter()
                .position(|o| o.map(D2LayoutEngine::as_d2) == current)
                .unwrap_or(0);
            commands.queue(CanvasAction::Engine(options[(idx + 1) % options.len()]));
        }
        Keyboard::ToggleSketch => {
            hide_global_tooltip(&mut tip_q);
            close_all_dropdowns(&mut portal_q, None);
            commands.queue(CanvasAction::ToggleSketch);
        }
        Keyboard::CycleTheme { reverse } => {
            let current = vars_q
                .iter()
                .next()
                .and_then(|v| v.get_d2_config("theme").or_else(|| v.get_d2_config("theme-id")))
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let themes = crate::canvas::vars::D2_THEMES;
            let idx = themes.iter().position(|t| t.id == current).unwrap_or(0);
            let next = if reverse {
                (idx + themes.len() - 1) % themes.len()
            } else {
                (idx + 1) % themes.len()
            };
            commands.queue(CanvasAction::Theme(themes[next].id));
        }
        _ => {}
    }
}

fn move_tool_cursor(
    mode: Res<CanvasToolMode>,
    hover: Res<crate::canvas::arrow::CanvasHover>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut cursors: Query<(&ToolCursor, &mut Node, &mut Visibility)>,
) {
    let position = windows.single().ok().and_then(Window::cursor_position);
    for (cursor, mut node, mut visibility) in &mut cursors {
        let active = matches!(
            (cursor, &*mode),
            (ToolCursor::Connect, CanvasToolMode::ConnectArrow(_))
                | (ToolCursor::Delete, CanvasToolMode::Delete)
        );
        if active
            && hover.on_canvas
            && let Some(pos) = position
        {
            node.left = Val::Px(pos.x + 12.);
            node.top = Val::Px(pos.y + 12.);
            visibility.set_if_neq(Visibility::Visible);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

fn sync_tool_visuals(
    mode: Res<CanvasToolMode>,
    configs: Query<&crate::canvas::CanvasVars>,
    mut buttons: Query<(
        &ToolButtonTooltip,
        Has<ConnectToolBtn>,
        Has<DeleteToolBtn>,
        Has<vars::VarsSketchBtn>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let connecting = matches!(*mode, CanvasToolMode::ConnectArrow(_));
    let sketching = configs
        .single()
        .is_ok_and(|v| v.get_d2_config("sketch") == Some("true"));
    for (tooltip, connect, delete, sketch, mut bg, mut border) in &mut buttons {
        let (fill, stroke) = if delete && *mode == CanvasToolMode::Delete {
            (
                Color::srgba(0.86, 0.12, 0.16, 0.58),
                crate::canvas::arrow::DELETE_COLOR,
            )
        } else if connect && connecting || sketch && sketching {
            (
                Color::srgba(0.22, 0.55, 0.96, 0.42),
                Color::srgb(0.40, 0.75, 1.),
            )
        } else if tooltip.hovered {
            (
                Color::srgb(0.22, 0.25, 0.31),
                Color::srgba(1., 1., 1., 0.40),
            )
        } else {
            (
                Color::srgb(0.16, 0.18, 0.22),
                Color::srgba(1., 1., 1., 0.22),
            )
        };
        bg.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(stroke));
    }
}

fn on_tool_btn_hover(hover: On<PointerOver>, mut buttons: Query<&mut ToolButtonTooltip>) {
    if let Ok(mut tooltip) = buttons.get_mut(hover.entity) {
        tooltip.hovered = true;
        tooltip.timer = 0.;
    }
}

fn on_tool_btn_unhover(
    unhover: On<PointerOut>,
    mut buttons: Query<&mut ToolButtonTooltip>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
) {
    if let Ok(mut tooltip) = buttons.get_mut(unhover.entity) {
        tooltip.hovered = false;
        tooltip.timer = 0.;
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
    sketch: Query<Entity, With<vars::VarsSketchBtn>>,
    mut tips: Query<&mut ToolButtonTooltip>,
    children: Query<&Children>,
    mut icons: Query<&mut UiTransform, With<vut::SvgSurface>>,
    mut texts: Query<&mut Text>,
) {
    let root = layouts.single().copied().unwrap_or_default();
    let config = configs.single().ok();
    let value = |key| config.and_then(|v| v.get_d2_config(key));
    let mut update = |entity: Entity, label: &str| {
        if let Ok(mut tip) = tips.get_mut(entity) {
            if tip.text != label {
                tip.text = label.into();
            }
        } else if let Ok(mut text) = texts.get_mut(entity)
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
        if label.target.is_none()
            && label.direction
            && let Ok(children) = children.get(e)
        {
            use crate::canvas::D2Direction::*;
            let angle = match settings.direction {
                Some(Left) => 180.,
                Some(Up) => -90.,
                Some(Right) => 0.,
                Some(Down) | None => 90.,
            };
            for child in children.iter() {
                if let Ok(mut icon) = icons.get_mut(child) {
                    let rotation = Rot2::degrees(angle);
                    if icon.rotation != rotation {
                        icon.rotation = rotation;
                    }
                }
            }
        }
        update(e, &label.text(settings));
    }
    for e in &theme {
        update(
            e,
            &format!(
                "Theme: {}",
                value("theme").or_else(|| value("theme-id")).unwrap_or("0")
            ),
        );
    }
    for e in &engine {
        update(
            e,
            &format!("Engine: {}", value("layout-engine").unwrap_or("Default")),
        );
    }
    for e in &sketch {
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

#[test]
fn toolbar_has_uniform_svg_buttons() {
    let mut world = World::new();
    let root = world.spawn_empty().id();
    world.commands().entity(root).with_children(|row| {
        spawn_toolbar_window(row, &VutEnvironment::default(), root);
    });
    world.flush();
    let mut buttons = world.query_filtered::<(&Node, &Children), With<ToolButtonTooltip>>();
    assert_eq!(buttons.iter(&world).count(), 11);
    for (button, children) in buttons.iter(&world) {
        assert_eq!((button.width, button.height), (Val::Px(36.), Val::Px(36.)));
        let id = children[0];
        let icon = world.get::<Node>(id).unwrap();
        assert_eq!((icon.width, icon.height), (Val::Px(20.), Val::Px(20.)));
        let vut::SvgSource::Markup { svg, .. } = &world.get::<vut::SvgSurface>(id).unwrap().source
        else {
            panic!("expected inline SVG")
        };
        let doc = roxmltree::Document::parse(svg).unwrap();
        assert_eq!(doc.root_element().attribute("viewBox"), Some("0 0 24 24"));
    }
}

#[test]
fn cursor_badges_follow_tool_and_canvas_hover() {
    use crate::canvas::arrow::CanvasHover;
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let mut window = Window::default();
    window.set_cursor_position(Some(Vec2::new(120., 90.)));
    world.spawn((window, bevy::window::PrimaryWindow));
    let connect = world
        .spawn((ToolCursor::Connect, Node::default(), Visibility::Hidden))
        .id();
    let delete = world
        .spawn((ToolCursor::Delete, Node::default(), Visibility::Hidden))
        .id();
    for (mode, on_canvas, expected) in [
        (CanvasToolMode::ConnectArrow(vec![]), true, Some(connect)),
        (CanvasToolMode::ConnectArrow(vec![connect]), false, None),
        (CanvasToolMode::Delete, true, Some(delete)),
        (CanvasToolMode::SelectAndDrag, true, None),
    ] {
        world.insert_resource(mode);
        world.insert_resource(CanvasHover {
            on_canvas,
            ..default()
        });
        world.run_system_once(move_tool_cursor).unwrap();
        for entity in [connect, delete] {
            assert_eq!(
                world.get::<Visibility>(entity) == Some(&Visibility::Visible),
                expected == Some(entity)
            );
        }
    }
}
