use bevy::prelude::*;

use super::D2SvgViewportSlot;
use super::svg_img::IconFetchChannel;

use crate::windows::d2_source_code::D2SourceState;

#[derive(Component)]
struct Playback {
    frames: Vec<Entity>,
    active: usize,
    timer: Timer,
}

fn advance_frames(
    time: Res<Time>,
    mut players: Query<&mut Playback>,
    mut visibility: Query<&mut Visibility>,
) {
    for mut player in &mut players {
        let ticks = player.timer.tick(time.delta()).times_finished_this_tick() as usize;
        let next = (player.active + ticks) % player.frames.len();
        if next == player.active {
            continue;
        }
        if let Ok([mut previous, mut current]) =
            visibility.get_many_mut([player.frames[player.active], player.frames[next]])
        {
            *previous = Visibility::Hidden;
            *current = Visibility::Inherited;
            player.active = next;
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod d2_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = requestRenderD2)]
        pub fn request_render_d2(code: &str, animate_interval: u32);

        #[wasm_bindgen(js_name = getD2RenderVersion)]
        pub fn get_d2_render_version() -> u32;

        #[wasm_bindgen(js_name = readD2Error)]
        pub fn read_error() -> String;

        #[wasm_bindgen(js_name = readLatestD2Svg)]
        pub fn read_latest_d2_svg() -> String;
        #[wasm_bindgen(js_name = readD2Preview)]
        pub fn read_preview(index: u32) -> String;
        #[wasm_bindgen(js_name = getD2FrameCount)]
        pub fn frame_count() -> u32;
        #[wasm_bindgen(js_name = getD2FrameDelay)]
        pub fn frame_delay() -> f64;
        #[wasm_bindgen(js_name = readD2Overlay)]
        pub fn read_overlay(index: u32) -> String;
    }
}

pub struct D2Plugin;

impl Plugin for D2Plugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                trigger_d2_compile_on_edit,
                poll_d2_svg_result,
                advance_frames,
            ),
        );
    }
}

fn trigger_d2_compile_on_edit(source: Res<D2SourceState>) {
    if !source.is_changed() {
        return;
    }
    // D2 needs the entire board tree and root config for animated SVGs.
    #[cfg(target_arch = "wasm32")]
    d2_bridge::request_render_d2(
        &source.code,
        crate::canvas::import::animation_interval(&source.code),
    );
}

#[cfg(any(target_arch = "wasm32", test))]
fn spawn_frames(
    commands: &mut Commands,
    stage: Entity,
    slot: &mut D2SvgViewportSlot,
    viewport: &Node,
    icons: &IconFetchChannel,
    original: &str,
    count: u32,
    delay_ms: f64,
    read: impl Fn(u32) -> (String, String),
) -> Result<(), String> {
    let mut frames = Vec::new();
    for i in 0..count {
        let (vector, overlay) = read(i);
        let svg = if vector.is_empty() { original } else { &vector };
        let parent = if count == 1 {
            stage
        } else {
            // Hidden frames still participate in layout, including on resize.
            let frame = commands
                .spawn((
                    ChildOf(stage),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(0),
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    if i == 0 {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    },
                    Pickable::IGNORE,
                ))
                .id();
            frames.push(frame);
            frame
        };
        super::spawn_svg_frame(commands, parent, slot, viewport, icons, svg, overlay)?;
    }
    if frames.len() > 1 {
        commands.entity(stage).insert(Playback {
            frames,
            active: 0,
            timer: Timer::new(
                std::time::Duration::from_secs_f64((delay_ms / 1000.).max(0.001)),
                TimerMode::Repeating,
            ),
        });
    }
    Ok(())
}

/// 2. 輪詢 JS 編譯版本號：只要 JS 算完新版 SVG，就重繪 2D SVG 視窗
fn poll_d2_svg_result(
    mut last_version: Local<u32>,
    mut commands: Commands,
    mut slot_q: Query<(Entity, &mut D2SvgViewportSlot, &Node)>,
    icon_channel: Res<IconFetchChannel>,
    #[cfg(target_arch = "wasm32")] mut download: Query<
        &mut Visibility,
        With<super::SvgDownloadButton>,
    >,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let Ok((stage_entity, mut slot, slot_node)) = slot_q.single_mut() else {
            return;
        };
        let current_ver = d2_bridge::get_d2_render_version();
        // A reopened preview needs the current SVG even if the source has not changed.
        if current_ver == 0 || (current_ver == *last_version && !slot.is_added()) {
            return;
        }
        *last_version = current_ver;

        let error = d2_bridge::read_error();
        let original = d2_bridge::read_latest_d2_svg();
        commands
            .entity(stage_entity)
            .remove::<Playback>()
            .despawn_children();
        let result = if error.is_empty() {
            let count = d2_bridge::frame_count();
            let delay = d2_bridge::frame_delay();
            spawn_frames(
                &mut commands,
                stage_entity,
                &mut slot,
                slot_node,
                &icon_channel,
                &original,
                count,
                delay,
                |i| (d2_bridge::read_preview(i), d2_bridge::read_overlay(i)),
            )
        } else {
            Err(error)
        };
        slot.latest_svg = original;
        for mut visibility in &mut download {
            *visibility = if !slot.latest_svg.is_empty() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if let Err(error) = result {
            // The browser may still display D2's SVG when VUT cannot parse it.
            commands
                .entity(stage_entity)
                .despawn_children()
                .with_children(|stage| {
                    stage.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(16.),
                            right: Val::Px(16.),
                            top: Val::Px(16.),
                            ..default()
                        },
                        Text::new(preview_error(&error)),
                        TextLayout::linebreak(bevy::text::LineBreak::WordOrCharacter),
                        TextFont {
                            font_size: bevy::text::FontSize::Px(15.),
                            ..default()
                        },
                        TextColor(Color::srgb(0.62, 0.13, 0.10)),
                        Pickable::IGNORE,
                    ));
                });
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (&mut last_version, &mut commands, &mut slot_q, &icon_channel);
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn preview_error(error: &str) -> String {
    let hint = if error.contains("edge from grid") && error.contains("cannot enter itself") {
        "Grid cells cannot connect directly to their own children. Switch to Hierarchical or wrap the parent in another container.\n\n"
    } else {
        ""
    };
    format!("D2 preview unavailable\n\n{hint}{error}")
}

#[test]
fn grid_error_keeps_source_locations() {
    let error = "index:8:26: edge from grid cell a cannot enter itself";
    let message = preview_error(error);
    assert!(message.contains("Hierarchical") && message.contains(error));
    assert!(!preview_error("index:1:2: syntax error").contains("Hierarchical"));
}

#[test]
fn playback_reuses_the_same_nodes_and_switches_visibility_together() {
    use bevy::ecs::system::RunSystemOnce;
    use std::time::Duration;
    let mut world = World::new();
    world.init_resource::<Time>();
    let stage = world.spawn(Node::default()).id();
    let mut slot = D2SvgViewportSlot {
        vb_x: 0.,
        vb_y: 0.,
        vb_w: 1.,
        vb_h: 1.,
        latest_svg: String::new(),
    };
    let viewport = Node {
        width: px(400),
        height: px(300),
        ..default()
    };
    spawn_frames(&mut world.commands(),stage,&mut slot,&viewport,&IconFetchChannel::default(),"",2,200.,|i|{
        (format!(r#"<svg viewBox="0 0 200 100"><rect width="20" height="10"/><text x="10" y="20">{i}</text></svg>"#),String::new())
    }).unwrap();
    world.flush();
    let frames = world.get::<Playback>(stage).unwrap().frames.clone();
    let children = |w: &World| {
        frames
            .iter()
            .map(|e| w.get::<Children>(*e).unwrap().iter().collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let original = children(&world);
    for (ms, visible) in [(0, 0), (199, 0), (1, 1), (200, 0), (600, 1)] {
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(ms));
        world.run_system_once(advance_frames).unwrap();
        assert_eq!(
            world.get::<Visibility>(frames[visible]),
            Some(&Visibility::Inherited)
        );
        assert_eq!(
            world.get::<Visibility>(frames[1 - visible]),
            Some(&Visibility::Hidden)
        );
        assert_eq!(children(&world), original);
    }
}
