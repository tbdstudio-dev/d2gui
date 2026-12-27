use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::ui::FocusPolicy;
use vut::{DropdownSelect, VutEnvironment, Widget};

/// 標記由通用下拉選單建立的 Portal 浮層
#[derive(Component)]
pub struct DropdownPortal {
    pub anchor: Entity,
}

/// 標記下拉選單的觸發按鈕本體（用於點擊外部判定）
#[derive(Component)]
pub struct DropdownTrigger;

/// 標記支援滾輪捲動的下拉選單列表容器
#[derive(Component)]
pub struct DropdownScrollList;

/// 當任一下拉選單被點擊展開時觸發的全域事件（供外部模組監聽，例如隱藏 Tooltip）
#[derive(Event)]
pub struct DropdownOpened {
    #[allow(dead_code)]
    pub anchor: Entity,
}

/// 通用下拉選單系統插件：提供滾輪捲動、互斥展開與點擊外部自動收合
pub struct DropdownPlugin;

impl Plugin for DropdownPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (scroll_dropdown_lists, close_dropdowns_on_outside_click),
        );
    }
}

/// 關閉所有開啟中的下拉選單（可選擇保留某個 anchor 的選單不關）
pub fn close_all_dropdowns(
    portal_q: &mut Query<(&mut Node, &DropdownPortal)>,
    except_anchor: Option<Entity>,
) {
    for (mut node, portal) in portal_q {
        if Some(portal.anchor) == except_anchor {
            continue;
        }
        if node.display != Display::None {
            node.display = Display::None;
        }
    }
}

/// 供畫布與輸入框系統呼叫：判斷滑鼠目前是否正停留在任一開啟的下拉選單上
pub fn is_cursor_over_dropdown(
    window: &Window,
    portal_q: &Query<(&Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
) -> bool {
    let Some(cursor_pos) = window.cursor_position() else {
        return false;
    };
    for (node, computed, transform) in portal_q {
        if node.display == Display::None {
            continue;
        }
        if is_point_inside_node(cursor_pos, computed, transform) {
            return true;
        }
    }
    false
}

fn is_point_inside_node(
    point: Vec2,
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
) -> bool {
    let inv_scale = computed.inverse_scale_factor();
    let center = transform.translation * inv_scale;
    let half = computed.size() * inv_scale * 0.5;
    point.x >= center.x - half.x
        && point.x <= center.x + half.x
        && point.y >= center.y - half.y
        && point.y <= center.y + half.y
}

/// 點擊選單與觸發按鈕以外的空白處時，自動關閉所有開啟中的下拉選單
fn close_dropdowns_on_outside_click(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    trigger_q: Query<(&ComputedNode, &UiGlobalTransform), With<DropdownTrigger>>,
    mut portal_q: Query<(&mut Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
) {
    if !mouse_buttons.just_pressed(MouseButton::Left)
        && !mouse_buttons.just_pressed(MouseButton::Right)
    {
        return;
    }

    let any_open = portal_q.iter().any(|(n, _, _)| n.display != Display::None);
    if !any_open {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    for (node, computed, transform) in &portal_q {
        if node.display != Display::None && is_point_inside_node(cursor_pos, computed, transform) {
            return;
        }
    }

    for (computed, transform) in &trigger_q {
        if is_point_inside_node(cursor_pos, computed, transform) {
            return;
        }
    }

    for (mut node, _, _) in &mut portal_q {
        if node.display != Display::None {
            node.display = Display::None;
        }
    }
}

/// 滾輪系統：當滑鼠停在開啟的長清單上時平滑捲動
fn scroll_dropdown_lists(
    mut wheel_events: MessageReader<MouseWheel>,
    windows: Query<&Window>,
    mut list_q: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            &mut ScrollPosition,
            &ChildOf,
        ),
        With<DropdownScrollList>,
    >,
    portal_q: Query<&Node, With<DropdownPortal>>,
) {
    let mut delta_y = 0.0;
    for ev in wheel_events.read() {
        let dy = match ev.unit {
            MouseScrollUnit::Line => ev.y * 28.0,
            MouseScrollUnit::Pixel => ev.y,
        };
        delta_y -= dy;
    }
    if delta_y == 0.0 {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    for (computed, transform, mut scroll, parent) in &mut list_q {
        let is_open = portal_q
            .get(parent.parent())
            .map(|n| n.display != Display::None)
            .unwrap_or(false);
        if !is_open {
            continue;
        }

        if is_point_inside_node(cursor_pos, computed, transform) {
            let max_scroll = ((computed.content_size().y - computed.size().y)
                * computed.inverse_scale_factor())
            .max(0.0);
            scroll.y = (scroll.y + delta_y).clamp(0.0, max_scroll);
        }
    }
}
struct TriggerButtonWidget<M: Bundle + Send + Sync + 'static> {
    initial_label: String,
    min_width: f32,
    marker: M,
}

impl<M: Bundle + Send + Sync + 'static> Widget for TriggerButtonWidget<M> {
    fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, _env: &VutEnvironment) -> Entity {
        parent
            .spawn((
                DropdownTrigger,
                Node {
                    min_width: Val::Px(self.min_width),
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
            ))
            .with_children(|btn| {
                btn.spawn((
                    self.marker,
                    Text::new(self.initial_label),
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
            .observe(
                |hover: On<PointerOver>, mut q: Query<(&mut BackgroundColor, &mut BorderColor)>| {
                    if let Ok((mut bg, mut bd)) = q.get_mut(hover.entity) {
                        bg.0 = Color::srgb(0.22, 0.25, 0.31);
                        *bd = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.40));
                    }
                },
            )
            .observe(
                |out: On<PointerOut>, mut q: Query<(&mut BackgroundColor, &mut BorderColor)>| {
                    if let Ok((mut bg, mut bd)) = q.get_mut(out.entity) {
                        bg.0 = Color::srgb(0.16, 0.18, 0.22);
                        *bd = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22));
                    }
                },
            )
            .id()
    }
}

struct MenuListWidget<F> {
    min_width: f32,
    max_height: Option<f32>,
    build_items: F,
}

impl<F> Widget for MenuListWidget<F>
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>) + Send + Sync + 'static,
{
    fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, _env: &VutEnvironment) -> Entity {
        let mut node = Node {
            min_width: Val::Px(self.min_width),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            ..default()
        };

        if let Some(max_h) = self.max_height {
            node.max_height = Val::Px(max_h);
            node.overflow = Overflow::scroll_y();
        }

        let mut cmd = parent.spawn((node, ScrollPosition::default(), FocusPolicy::Block));
        if self.max_height.is_some() {
            cmd.insert(DropdownScrollList);
        }

        let menu_ent = cmd.with_children(self.build_items).id();

        // 關鍵修正：MenuListWidget 的直接父節點（ChildOf）就是 DropdownSelect 建立的真正 Portal！
        parent.commands().queue(move |world: &mut World| {
            if let Some(child_of) = world.get::<ChildOf>(menu_ent) {
                let portal_ent = child_of.parent();
                if let Ok(mut ec) = world.get_entity_mut(portal_ent) {
                    ec.insert((
                        DropdownPortal {
                            anchor: Entity::PLACEHOLDER,
                        },
                        FocusPolicy::Block,
                    ));
                }
            }
        });

        menu_ent
    }
}

/// 建立通用下拉選單（底層基於 `vut::DropdownSelect`）
pub fn spawn_dropdown<M, F>(
    parent: &mut ChildSpawnerCommands<'_>,
    env: &VutEnvironment,
    initial_label: impl Into<String>,
    min_btn_width: f32,
    min_menu_width: f32,
    max_menu_height: Option<f32>,
    label_marker: M,
    build_items: F,
) -> Entity
where
    M: Bundle + Send + Sync + 'static,
    F: FnOnce(&mut ChildSpawnerCommands<'_>) + Send + Sync + 'static,
{
    let trigger = TriggerButtonWidget {
        initial_label: initial_label.into(),
        min_width: min_btn_width,
        marker: label_marker,
    };
    spawn_dropdown_with_trigger(
        parent,
        env,
        trigger,
        min_menu_width,
        max_menu_height,
        build_items,
    )
}

pub(crate) fn spawn_dropdown_with_trigger(
    parent: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    trigger: impl Widget,
    min_menu_width: f32,
    max_menu_height: Option<f32>,
    build_items: impl FnOnce(&mut ChildSpawnerCommands<'_>) + Send + Sync + 'static,
) -> Entity {
    let menu = MenuListWidget {
        min_width: min_menu_width,
        max_height: max_menu_height,
        build_items,
    };

    let anchor = DropdownSelect::new(trigger, (menu,)).spawn(parent, env);

    // 將剛才透過 ChildOf 找到的 Portal 補上正確的 anchor 參照
    parent.commands().queue(move |world: &mut World| {
        let mut q = world.query::<&mut DropdownPortal>();
        for mut portal in q.iter_mut(world) {
            if portal.anchor == Entity::PLACEHOLDER {
                portal.anchor = anchor;
            }
        }
    });

    // 點擊觸發按鈕時，關閉「其他」開啟中的下拉選單並發送 DropdownOpened 事件
    parent.commands().entity(anchor).observe(
        move |click: On<PointerClick>,
              mut commands: Commands,
              mut portal_q: Query<(&mut Node, &DropdownPortal)>| {
            if click.button != PointerButton::Primary {
                return;
            }
            close_all_dropdowns(&mut portal_q, Some(anchor));
            commands.trigger(DropdownOpened { anchor });
        },
    );

    anchor
}

/// 在下拉選單內建立單一選項，點擊時會執行 `on_select` 並自動關閉所有下拉選單
pub fn spawn_dropdown_option<F>(menu: &mut ChildSpawnerCommands<'_>, label: &str, on_select: F)
where
    F: Fn(&mut Commands) + Send + Sync + 'static,
{
    spawn_option_with_swatch(menu, label, None, on_select);
}

pub(super) fn spawn_option_with_swatch(
    menu: &mut ChildSpawnerCommands<'_>,
    label: &str,
    color: Option<Color>,
    on_select: impl Fn(&mut Commands) + Send + Sync + 'static,
) {
    menu.spawn((
        Node {
            width: Val::Percent(100.0),
            flex_shrink: 0.0,
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(Color::NONE),
    ))
    .with_children(|row| {
        if let Some(color) = color {
            row.spawn((
                Node {
                    width: px(11),
                    height: px(11),
                    flex_shrink: 0.,
                    align_self: AlignSelf::Center,
                    margin: UiRect::right(px(7)),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(color),
                Pickable::IGNORE,
            ));
        }
        row.spawn((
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
                bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.12);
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
              mut commands: Commands,
              mut portal_q: Query<(&mut Node, &DropdownPortal)>| {
            click.propagate(false);
            on_select(&mut commands);
            close_all_dropdowns(&mut portal_q, None);
        },
    );
}
