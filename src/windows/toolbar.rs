use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::text::FontSize;
use vut::{HasModifier, VutEnvironment, Widget, docking::window::SubWindow};

use crate::canvas::{CanvasToolMode, ShapeSpawnCounter};
use crate::ui::UiRootEntity;
use crate::windows::{
    AddShapeModalOverlay,
    add_shape_modal::{AddShapeDraft, scroll_add_shape_select},
    spawn_add_shape_modal,
};

#[derive(Component)]
pub struct ToolbarWindow;

#[derive(Component)]
pub struct ConnectToolBtn;

#[derive(Component)]
pub struct ToolbarDropdownBtn;

#[derive(Component)]
pub struct ToolbarDropdownLabel;

#[derive(Component)]
pub struct ToolbarFakeDropdownMenu;

#[derive(Component)]
pub struct ToolButtonTooltip {
    pub text: &'static str,
    pub hovered: bool,
    pub timer: f32,
}

#[derive(Component)]
pub struct GlobalTooltipBubble;

#[derive(Component)]
pub struct GlobalTooltipText;

#[derive(Event)]
pub struct ToggleToolbarWindow;

pub struct ToolbarPlugin;

impl Plugin for ToolbarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AddShapeDraft>()
            .add_systems(
                Startup,
                (
                    init_toolbar_window,
                    init_global_tooltip,
                    init_toolbar_fake_dropdown,
                ),
            )
            .add_systems(
                Update,
                (
                    scroll_add_shape_select,
                    update_global_tooltip,
                    sync_connect_tool_btn_visual,
                ),
            )
            .add_observer(on_toggle_toolbar_window);
    }
}

fn init_toolbar_window(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    let env = VutEnvironment::default();
    let drag_boundary = ui_root.0;

    commands.entity(drag_boundary).with_children(|root| {
        spawn_toolbar_window(root, &env, drag_boundary);
    });
}

fn init_global_tooltip(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    commands.entity(ui_root.0).with_children(|root| {
        root.spawn((
            GlobalTooltipBubble,
            Visibility::Hidden,
            ZIndex(500),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.2)),
            BackgroundColor(Color::srgb(0.08, 0.09, 0.11)),
            Pickable::IGNORE,
        ))
        .with_children(|tip| {
            tip.spawn((
                GlobalTooltipText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.94, 0.98)),
                Pickable::IGNORE,
            ));
        });
    });
}

fn init_toolbar_fake_dropdown(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    let items = vec!["a", "b", "c"];

    commands.entity(ui_root.0).with_children(|root| {
        root.spawn((
            ToolbarFakeDropdownMenu,
            Visibility::Hidden,
            ZIndex(450),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                min_width: Val::Px(120.0),
                padding: UiRect::all(Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.2)),
            BackgroundColor(Color::srgb(0.11, 0.13, 0.16)),
        ))
        .with_children(|menu| {
            for label in items {
                menu.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|item| {
                    item.spawn((
                        Text::new(label),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        Pickable::IGNORE,
                    ));
                })
                .observe(

                    |mut over: On<PointerOver>, mut bg_q: Query<&mut BackgroundColor>| {
                        if let Ok(mut bg) = bg_q.get_mut(over.entity) {
                            bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.10);
                        }
                        over.propagate(false);
                    },
                )
                .observe(

                    |mut out: On<PointerOut>, mut bg_q: Query<&mut BackgroundColor>| {
                        if let Ok(mut bg) = bg_q.get_mut(out.entity) {
                            bg.0 = Color::NONE;
                        }
                        out.propagate(false);
                    },
                )
                .observe(
                    move |mut click: On<PointerClick>,
                          mut menu_q: Query<&mut Visibility, With<ToolbarFakeDropdownMenu>>,
                          mut label_q: Query<&mut Text, With<ToolbarDropdownLabel>>| {
                        click.propagate(false);
                        if let Ok(mut text) = label_q.single_mut() {
                            text.0 = label.to_string();
                        }
                        if let Ok(mut vis) = menu_q.single_mut() {
                            *vis = Visibility::Hidden;
                        }
                    },
                );
            }
        });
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
        .width(Val::Px(400.0))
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
                spawn_icon_tool_button(row, "+", "Add Shape").observe(on_add_shape_click);

                spawn_icon_tool_button(row, "↗", "Connect Shapes (Click two shapes)")
                    .insert(ConnectToolBtn)
                    .observe(on_connect_tool_click);

                spawn_icon_tool_button(row, "×", "Delete (Coming soon)").observe(
                    |mut click: On<PointerClick>| {
                        click.propagate(false);
                        info!("Clicked Delete tool");
                    },
                );

                spawn_dropdown_tool_button(row, "a", "Select Option")
                    .insert(ToolbarDropdownBtn)
                    .observe(on_toggle_fake_dropdown);
            });
        });
}

fn spawn_icon_tool_button<'a>(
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

fn spawn_dropdown_tool_button<'a>(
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
            min_width: Val::Px(76.0),
            height: Val::Px(36.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(0.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        },
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
        BackgroundColor(Color::srgb(0.16, 0.18, 0.22)),
    ));

    cmd.with_children(|btn| {
        btn.spawn((
            ToolbarDropdownLabel,
            Text::new(initial_label),
            TextFont {
                font_size: FontSize::Px(13.5),
                ..default()
            },
            TextColor(Color::WHITE),
            Pickable::IGNORE,
        ));
        btn.spawn((
            Text::new("▼"),
            TextFont {
                font_size: FontSize::Px(10.0),
                ..default()
            },
            TextColor(Color::srgb(0.65, 0.70, 0.78)),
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
) {
    click.propagate(false);
    if let Ok(mut vis) = tip_q.single_mut() {
        *vis = Visibility::Hidden;
    }

    // 點擊 ↗ 按鈕可在「連線模式」與「一般拖曳模式」之間切換
    *mode = match *mode {
        CanvasToolMode::ConnectArrow(_) => CanvasToolMode::SelectAndDrag,
        CanvasToolMode::SelectAndDrag => CanvasToolMode::ConnectArrow(Vec::new()),
    };
}

/// 根據 CanvasToolMode 自動同步 ↗ 按鈕的高亮外觀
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
    if let Ok(mut vis) = tip_q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

fn update_global_tooltip(
    time: Res<Time>,
    mut btn_q: Query<(&mut ToolButtonTooltip, &UiGlobalTransform, &ComputedNode)>,
    mut tip_q: Query<(&mut Visibility, &mut Node), With<GlobalTooltipBubble>>,
    mut text_q: Query<&mut Text, With<GlobalTooltipText>>,
) {
    const DELAY: f32 = 0.4;

    for (mut tooltip, transform, computed) in &mut btn_q {
        if !tooltip.hovered {
            continue;
        }
        tooltip.timer += time.delta_secs();
        if tooltip.timer >= DELAY {
            if let Ok((mut vis, mut node)) = tip_q.single_mut() {
                let inv_scale = computed.inverse_scale_factor();
                let center = transform.translation * inv_scale;
                let half_size = computed.size() * inv_scale * 0.5;

                node.left = Val::Px((center.x - half_size.x - 14.0).max(0.0));
                node.top = Val::Px(center.y + half_size.y - 14.0 + 6.0);
                *vis = Visibility::Inherited;
            }
            if let Ok(mut text) = text_q.single_mut() {
                if text.0 != tooltip.text {
                    text.0 = tooltip.text.to_string();
                }
            }
        }
    }
}

fn on_toggle_fake_dropdown(
    mut click: On<PointerClick>,
    btn_q: Query<(&UiGlobalTransform, &ComputedNode), With<ToolbarDropdownBtn>>,
    mut menu_q: Query<(&mut Visibility, &mut Node), With<ToolbarFakeDropdownMenu>>,
    mut tip_q: Query<
        &mut Visibility,
        (With<GlobalTooltipBubble>, Without<ToolbarFakeDropdownMenu>),
    >,
) {
    click.propagate(false);
    if let Ok(mut tip_vis) = tip_q.single_mut() {
        *tip_vis = Visibility::Hidden;
    }

    if let (Ok((transform, computed)), Ok((mut vis, mut node))) =
        (btn_q.single(), menu_q.single_mut())
    {
        if *vis == Visibility::Hidden {
            let inv_scale = computed.inverse_scale_factor();
            let center = transform.translation * inv_scale;
            let half_size = computed.size() * inv_scale * 0.5;

            node.left = Val::Px((center.x - half_size.x - 14.0).max(0.0));
            node.top = Val::Px(center.y + half_size.y - 14.0 + 6.0);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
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
) {
    click.propagate(false);
    *mode = CanvasToolMode::SelectAndDrag;
    if let Ok(mut vis) = tip_q.single_mut() {
        *vis = Visibility::Hidden;
    }
    if !existing_modal.is_empty() {
        return;
    }

    let default_name = format!("Shape {}", counter.0 + 4);
    spawn_add_shape_modal(&mut commands, ui_root.0, default_name, &draft);
}

fn on_toggle_toolbar_window(
    _trigger: On<ToggleToolbarWindow>,
    mut commands: Commands,
    win_q: Query<Entity, With<ToolbarWindow>>,
    ui_root: Res<UiRootEntity>,
    mut tip_q: Query<
        &mut Visibility,
        (With<GlobalTooltipBubble>, Without<ToolbarFakeDropdownMenu>),
    >,
    mut menu_q: Query<&mut Visibility, With<ToolbarFakeDropdownMenu>>,
) {
    if let Ok(mut vis) = tip_q.single_mut() {
        *vis = Visibility::Hidden;
    }
    if let Ok(mut vis) = menu_q.single_mut() {
        *vis = Visibility::Hidden;
    }
    if let Ok(win_entity) = win_q.single() {
        commands.entity(win_entity).despawn();
    } else {
        let env = VutEnvironment::default();
        commands.entity(ui_root.0).with_children(|root| {
            spawn_toolbar_window(root, &env, ui_root.0);
        });
    }
}
