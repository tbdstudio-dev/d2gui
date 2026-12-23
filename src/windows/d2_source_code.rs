pub mod graph_to_code;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::events::{PointerClick, PointerDrag, PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use vut::{HasModifier, VutEnvironment, Widget, docking::window::SubWindow};

use crate::canvas::{CanvasArrow, CanvasShape, CanvasVars, LayoutSettings, spawn_initial_canvas};
use crate::ime_input::{ImeInputBox, ImeInputOptions, spawn_ime_input_with_options};
use crate::ui::UiRootEntity;
#[derive(Component)]
pub struct D2SourceWindow;

#[derive(Component, Default)]
pub struct D2SourceScrollViewport {
    pub hovered: bool,
}

#[derive(Component)]
pub struct D2SourceCodeTextArea;

#[derive(Component)]
pub struct D2SourceScrollTrack;

#[derive(Component)]
pub struct D2SourceScrollThumb;

#[derive(Event)]
pub struct ToggleD2SourceWindow;

#[derive(Resource, Default)]
pub struct D2SourceState {
    pub code: String,
}

pub struct D2SourceCodePlugin;

impl Plugin for D2SourceCodePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<D2SourceState>()
            .add_systems(
                Startup,
                init_d2_source_code_window.after(spawn_initial_canvas),
            )
            .add_systems(
                Update,
                (
                    sync_textarea_to_state,
                    scroll_d2_source_viewport,
                    auto_scroll_on_focus_or_edit,
                    update_d2_source_scrollbar,
                )
                    .chain(),
            )
            .add_systems(Last, persist_source)
            .add_observer(on_toggle_d2_source_window);
    }
}

fn init_d2_source_code_window(
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    mut state: ResMut<D2SourceState>,
    _all_layouts: Query<&LayoutSettings>,
    _all_vars: Query<&CanvasVars>,
    _all_shapes: Query<&CanvasShape>,
    _all_arrows: Query<&CanvasArrow>,
) {
    let env = VutEnvironment::default();
    let drag_boundary = ui_root.0;

    // 嘗試從 localStorage 載入儲存的 d2 source code
    let loaded_code = crate::canvas::import::get_saved_d2_code();
    if !loaded_code.is_empty() {
        state.code = loaded_code;
    } else {
        state.code = "".to_string();
    }

    let code_snapshot = state.code.clone();

    commands.entity(drag_boundary).with_children(|root| {
        spawn_d2_source_window(root, &env, drag_boundary, &code_snapshot);
    });
}

fn sync_textarea_to_state(
    mut commands: Commands,
    configs: Query<(Entity, &CanvasVars)>,
    area_q: Query<&ImeInputBox, (With<D2SourceCodeTextArea>, Changed<ImeInputBox>)>,
    mut state: ResMut<D2SourceState>,
) {
    for input in &area_q {
        if state.code != input.value {
            state.code = input.value.clone();
            let vars = crate::canvas::import::source_vars(&state.code);
            match (configs.single().ok(), vars) {
                (Some((e, old)), Some(new)) if *old != new => {
                    commands.entity(e).insert(new);
                }
                (Some((e, _)), None) => {
                    commands.entity(e).despawn();
                }
                (None, Some(new)) => {
                    commands.spawn(new);
                }
                _ => {}
            }
        }
    }
}
fn persist_source(
    state: Res<D2SourceState>,
    history: Res<crate::canvas::action::History>,
    mut pending: Local<bool>,
) {
    *pending |= state.is_changed();
    if !*pending || history.is_previewing() {
        return;
    }
    *pending = false;
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window()
        && let Ok(Some(storage)) = window.local_storage()
    {
        let _ = storage.set("vut_d2_source_code", &state.code);
    }
}

pub fn spawn_d2_source_window(
    root: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    drag_boundary: Entity,
    initial_code: &str,
) {
    let entity = SubWindow::new("D2 Source Code", drag_boundary)
        .frosted(true)
        .state_key("win_d2_source")
        .absolute()
        .left(Val::Px(24.0))
        .top(Val::Px(190.0))
        .width(Val::Px(500.0))
        .height(Val::Px(500.0))
        .min_size(Vec2::new(300., 160.))
        .flex_grow(0.0)
        .children((SourceEditor(initial_code),))
        .spawn(root, env);
    root.commands()
        .entity(entity)
        .insert((ZIndex(10), D2SourceWindow));
}

// The SubWindow body owns the area below the title bar, including when minimized.
struct SourceEditor<'a>(&'a str);

impl Widget for SourceEditor<'_> {
    fn spawn(self, parent: &mut ChildSpawnerCommands, _env: &VutEnvironment) -> Entity {
        parent
            .spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.),
                right: Val::Px(10.),
                top: Val::Px(10.),
                bottom: Val::Px(10.),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|body| {
                let textarea = spawn_ime_input_with_options(
                    body,
                    self.0,
                    ImeInputOptions {
                        allow_enter: true,
                        wrap: bevy::text::LineBreak::WordOrCharacter,
                    },
                );
                // Keep the input border fixed. Only the text and caret scroll.
                body.commands()
                    .entity(textarea)
                    .insert((
                        D2SourceCodeTextArea,
                        D2SourceScrollViewport::default(),
                        ScrollPosition::default(),
                    ))
                    .entry::<Node>()
                    .and_modify(|mut node| {
                        node.height = Val::Percent(100.);
                        node.min_height = Val::ZERO;
                        node.min_width = Val::ZERO;
                        node.align_items = AlignItems::FlexStart;
                        node.padding.right = Val::Px(18.);
                        node.overflow = Overflow {
                            x: OverflowAxis::Clip,
                            y: OverflowAxis::Scroll,
                        };
                    });
                body.commands()
                    .entity(textarea)
                    .observe(
                        |_over: On<PointerOver>, mut vp_q: Query<&mut D2SourceScrollViewport>| {
                            if let Ok(mut vp) = vp_q.single_mut() {
                                vp.hovered = true;
                            }
                        },
                    )
                    .observe(
                        |_out: On<PointerOut>, mut vp_q: Query<&mut D2SourceScrollViewport>| {
                            if let Ok(mut vp) = vp_q.single_mut() {
                                vp.hovered = false;
                            }
                        },
                    );

                // 右側 Scrollbar 軌道與滑塊（用 PointerClick 與 PointerDrag 處理互動）
                body.spawn((
                    D2SourceScrollTrack,
                    Visibility::Hidden,
                    ZIndex(30),
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(4.0),
                        top: Val::Px(4.0),
                        bottom: Val::Px(4.0),
                        width: Val::Px(10.0),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14)),
                ))
                .observe(on_scroll_track_click)
                .with_children(|track| {
                    track
                        .spawn((
                            D2SourceScrollThumb,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(0.0),
                                width: Val::Percent(100.0),
                                height: Val::Px(40.0),
                                border_radius: BorderRadius::all(Val::Px(5.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.45)),
                        ))
                        .observe(on_scroll_thumb_drag);
                });
            })
            .id()
    }
}

// ScrollPosition is logical and the scrollable content excludes the input border.
fn scroll_metrics(node: &ComputedNode) -> (f32, f32) {
    let scale = node.inverse_scale_factor();
    let border = node.border();
    let visible = (node.size().y - border.min_inset.y - border.max_inset.y).max(0.) * scale;
    (visible, (node.content_size().y * scale - visible).max(0.))
}

/// 滑鼠滾輪上下捲動 Viewport（懸停在視窗內或 TextArea 處於 focused 時生效）
fn scroll_d2_source_viewport(
    mut wheel_evr: MessageReader<MouseWheel>,
    area_q: Query<&ImeInputBox, With<D2SourceCodeTextArea>>,
    mut viewport_q: Query<(&D2SourceScrollViewport, &mut ScrollPosition, &ComputedNode)>,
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

    let Ok((vp, mut scroll_pos, computed)) = viewport_q.single_mut() else {
        return;
    };
    let is_focused = area_q.single().map(|i| i.focused).unwrap_or(false);

    if vp.hovered || is_focused {
        let (_, max_scroll) = scroll_metrics(computed);
        scroll_pos.y = (scroll_pos.y + delta_y).clamp(0.0, max_scroll);
    }
}

/// 直接拖曳右側 Scrollbar 滑塊時捲動內容（並阻止事件冒泡避免拖動外層 SubWindow）
fn on_scroll_thumb_drag(
    mut drag: On<PointerDrag>,
    mut viewport_q: Query<(&mut ScrollPosition, &ComputedNode), With<D2SourceScrollViewport>>,
    track_q: Query<&ComputedNode, With<D2SourceScrollTrack>>,
    thumb_q: Query<&ComputedNode, With<D2SourceScrollThumb>>,
) {
    drag.propagate(false);
    let (Ok((mut scroll_pos, viewport_node)), Ok(track_node), Ok(thumb_node)) =
        (viewport_q.single_mut(), track_q.single(), thumb_q.single())
    else {
        return;
    };

    let inv_scale = viewport_node.inverse_scale_factor();
    let (_, max_scroll) = scroll_metrics(viewport_node);
    if 0.0 >= max_scroll {
        return;
    }

    let track_h = track_node.size().y * inv_scale;
    let thumb_h = thumb_node.size().y * inv_scale;
    let max_thumb_travel = (track_h - thumb_h).max(1.0);

    let scroll_delta = (drag.delta.y / max_thumb_travel) * max_scroll;
    scroll_pos.y = (scroll_pos.y + scroll_delta).clamp(0.0, max_scroll);
}

/// 點擊右側 Scrollbar 軌道時快速跳轉到對應位置
fn on_scroll_track_click(
    mut click: On<PointerClick>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    mut viewport_q: Query<(&mut ScrollPosition, &ComputedNode), With<D2SourceScrollViewport>>,
    track_q: Query<(&UiGlobalTransform, &ComputedNode), With<D2SourceScrollTrack>>,
) {
    click.propagate(false);
    let (Ok(window), Ok((mut scroll_pos, viewport_node)), Ok((track_tf, track_node))) =
        (window_q.single(), viewport_q.single_mut(), track_q.single())
    else {
        return;
    };

    let Some(cursor) = window.cursor_position() else {
        return;
    };

    let inv_scale = viewport_node.inverse_scale_factor();
    let (_, max_scroll) = scroll_metrics(viewport_node);
    if 0.0 >= max_scroll {
        return;
    }

    let track_center_y = track_tf.translation.y * inv_scale;
    let track_h = (track_node.size().y * inv_scale).max(1.0);
    let track_top = track_center_y - track_h * 0.5;
    let ratio =
        ((cursor.y * window.scale_factor() * inv_scale - track_top) / track_h).clamp(0.0, 1.0);

    scroll_pos.y = ratio * max_scroll;
}

/// 只有當「文字內容」或「游標所在位置」真正改變時才自動跟隨捲動（延後 1 幀等 UI 排版更新完成）
fn auto_scroll_on_focus_or_edit(
    mut last_cursor: Local<Option<(Entity, usize)>>,
    mut pending_scroll: Local<bool>,
    area_q: Query<&ImeInputBox, With<D2SourceCodeTextArea>>,
    mut viewport_q: Query<(&mut ScrollPosition, &ComputedNode), With<D2SourceScrollViewport>>,
    cursors: Query<&Node, With<crate::ime_input::ImeCursor>>,
) {
    let Ok(input) = area_q.single() else {
        return;
    };
    if !input.focused {
        *last_cursor = None;
        *pending_scroll = false;
        return;
    }

    let current = Some((input.text_entity, input.cursor_byte));
    if *last_cursor != current {
        *last_cursor = current;
        // 先標記需要捲動，等下一幀 ComputedNode 更新出最新行高後再捲動
        *pending_scroll = true;
        return;
    }

    if !*pending_scroll {
        return;
    }
    *pending_scroll = false;

    let Ok((mut scroll_pos, computed)) = viewport_q.single_mut() else {
        return;
    };

    let inv_scale = computed.inverse_scale_factor();
    let (view_h, max_scroll) = scroll_metrics(computed);

    if 0.0 >= max_scroll {
        scroll_pos.y = 0.0;
        return;
    }

    let Ok(cursor) = cursors.get(input.cursor_entity) else {
        return;
    };
    let (Val::Px(top), Val::Px(height)) = (cursor.top, cursor.height) else {
        return;
    };
    let cursor_top_y = top + computed.padding().min_inset.y * inv_scale;
    let cursor_bottom_y = cursor_top_y + height;
    let padding = 28.0;

    if cursor_bottom_y > scroll_pos.y + view_h - padding {
        scroll_pos.y = (cursor_bottom_y - view_h + padding).clamp(0.0, max_scroll);
    } else if scroll_pos.y + padding > cursor_top_y {
        scroll_pos.y = (cursor_top_y - padding).max(0.0);
    }
}

/// 同步右側 Scrollbar 滑塊高度與位置
fn update_d2_source_scrollbar(
    mut viewport_q: Query<(&mut ScrollPosition, &ComputedNode), With<D2SourceScrollViewport>>,
    mut track_q: Query<(&mut Visibility, &ComputedNode), With<D2SourceScrollTrack>>,
    mut thumb_q: Query<&mut Node, With<D2SourceScrollThumb>>,
) {
    let (Ok((mut scroll_pos, viewport_node)), Ok((mut track_vis, track_node)), Ok(mut thumb_node)) = (
        viewport_q.single_mut(),
        track_q.single_mut(),
        thumb_q.single_mut(),
    ) else {
        return;
    };

    let inv_scale = viewport_node.inverse_scale_factor();
    let (view_h, max_scroll) = scroll_metrics(viewport_node);
    let content_h = view_h + max_scroll;
    if view_h <= 0. {
        return;
    }

    // Reflow can shorten the document when the window becomes wider.
    if scroll_pos.y > max_scroll {
        scroll_pos.y = max_scroll;
    }

    if 1.0 >= max_scroll || 0.0 >= content_h {
        *track_vis = Visibility::Hidden;
        return;
    }

    *track_vis = Visibility::Inherited;
    let track_h = track_node.size().y * inv_scale;
    let thumb_h = ((view_h / content_h) * track_h).max(24.).min(track_h);
    let ratio = (scroll_pos.y / max_scroll).clamp(0.0, 1.0);
    let max_thumb_top = (track_h - thumb_h).max(0.0);

    thumb_node.height = Val::Px(thumb_h);
    thumb_node.top = Val::Px(ratio * max_thumb_top);
}

fn on_toggle_d2_source_window(
    _trigger: On<ToggleD2SourceWindow>,
    mut commands: Commands,
    win_q: Query<Entity, With<D2SourceWindow>>,
    ui_root: Res<UiRootEntity>,
    state: Res<D2SourceState>,
) {
    if let Ok(win_entity) = win_q.single() {
        commands.entity(win_entity).despawn();
    } else {
        let env = VutEnvironment::default();
        let code_snapshot = state.code.clone();
        commands.entity(ui_root.0).with_children(|root| {
            spawn_d2_source_window(root, &env, ui_root.0, &code_snapshot);
        });
    }
}

#[cfg(test)]
#[test]
fn source_editor_reflows_with_window_body() {
    use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::input::InputPlugin,
        bevy::window::WindowPlugin::default(),
        bevy::picking::DefaultPickingPlugins,
        AssetPlugin::default(),
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        crate::ime_input::ImeInputPlugin,
    ))
    .init_asset::<Image>()
    .init_asset::<TextureAtlasLayout>();
    let world = app.world_mut();
    let camera = world
        .spawn((
            Camera2d,
            Camera {
                computed: ComputedCameraValues {
                    target_info: Some(RenderTargetInfo {
                        physical_size: UVec2::new(1200, 900),
                        scale_factor: 1.,
                    }),
                    ..default()
                },
                ..default()
            },
        ))
        .id();
    let code = "x".repeat(300);
    let root = world
        .spawn((
            Node {
                width: Val::Px(500.),
                height: Val::Px(360.),
                ..default()
            },
            UiTargetCamera(camera),
        ))
        .id();
    world.commands().entity(root).with_children(|body| {
        SourceEditor(&code).spawn(body, &VutEnvironment::default());
    });
    world.flush();
    let (area, input) = world
        .query::<(Entity, &ImeInputBox)>()
        .single(world)
        .unwrap();
    let text = input.text_entity;
    let font = world
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(std::fs::read("assets/font.ttf").unwrap()));
    world.get_mut::<TextFont>(text).unwrap().font = font.into();
    world.get_mut::<ImeInputBox>(area).unwrap().selection_anchor = Some(0);
    let mut heights = Vec::new();
    for (width, height) in [(500., 360.), (320., 180.), (500., 360.)] {
        let mut body = app.world_mut().get_mut::<Node>(root).unwrap();
        body.width = Val::Px(width);
        body.height = Val::Px(height);
        app.update();
        app.update();
        let world = app.world();
        let viewport = world.get::<ComputedNode>(area).unwrap();
        let measured = world.get::<ComputedNode>(text).unwrap();
        assert_eq!(viewport.size(), Vec2::new(width - 20., height - 20.));
        assert!(measured.size().x < viewport.size().x);
        let layout = world
            .get::<bevy::text::ComputedTextBlock>(text)
            .unwrap()
            .buffer();
        let highlight = &world
            .get::<bevy::text::TextLayoutInfo>(text)
            .unwrap()
            .selection_rects;
        assert_eq!(highlight.len(), layout.len());
        assert!(highlight.iter().all(|r| r.width() > 0. && r.height() > 0.));
        assert!(layout.width() <= measured.size().x + 1.);
        assert!(layout.height() <= measured.size().y + 1.);
        assert_eq!(scroll_metrics(viewport).1 > 0., width == 320.);
        heights.push(measured.size().y);
        assert_eq!(world.get::<Text>(text).unwrap().0, code);
    }
    assert!(heights[1] > heights[0]);
    assert_eq!(heights[0], heights[2]);
}

#[cfg(test)]
#[test]
fn source_edits_replace_toolbar_vars() {
    let mut app = App::new();
    app.init_resource::<D2SourceState>()
        .add_systems(Update, sync_textarea_to_state);
    let world = app.world_mut();
    let root = world.spawn_empty().id();
    world.commands().entity(root).with_children(|body| {
        SourceEditor("vars.d2-config.theme-id: 3\nvars.d2-config.sketch: true\na -> b")
            .spawn(body, &VutEnvironment::default());
    });
    world.flush();
    app.update();
    let world = app.world_mut();
    let vars = world.query::<&CanvasVars>().single(world).unwrap();
    assert_eq!(vars.get_d2_config("theme-id"), Some("3"));
    assert_eq!(vars.get_d2_config("sketch"), Some("true"));
    let area = world
        .query_filtered::<Entity, With<D2SourceCodeTextArea>>()
        .single(world)
        .unwrap();
    world.get_mut::<ImeInputBox>(area).unwrap().value =
        "vars: {d2-config: {theme-id: 5}}\na -> b".into();
    app.update();
    let world = app.world_mut();
    let vars = world.query::<&CanvasVars>().single(world).unwrap();
    assert_eq!(vars.get_d2_config("theme-id"), Some("5"));
    assert_eq!(vars.get_d2_config("sketch"), None);
    world.get_mut::<ImeInputBox>(area).unwrap().value = "a -> b".into();
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&CanvasVars>().iter(world).count(), 0);
}
