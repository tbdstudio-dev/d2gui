mod d2_tool;
pub mod svg_img;
mod svg_parser;

use crate::ui::UiRootEntity;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::text::FontSize;
use svg_img::{IconFetchChannel, poll_fetched_d2_icons};
use svg_parser::{d2_dash_svg_to_smil, diagram_svg, extract_svg_texts, inner_viewbox};
use vut::{
    AnimatedVector, AnimatedVectorView, Column, HasModifier, VutEnvironment, Widget,
    docking::window::SubWindow, vut,
};

const INITIAL_WIN_W: f32 = 524.0;
const INITIAL_WIN_H: f32 = 576.0;

#[derive(Event)]
pub struct ToggleD2SvgWindow;

pub struct SvgImgPlugin;

impl Plugin for SvgImgPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<IconFetchChannel>()
            .add_systems(Startup, init_svg_img_window)
            .add_plugins((d2_tool::D2Plugin,))
            .add_systems(Update, poll_fetched_d2_icons)
            .add_systems(
                PostUpdate,
                resolve_svg_window_position.after(bevy::ui::UiSystems::Layout),
            )
            .add_observer(on_toggle_d2_svg_window);
    }
}

fn init_svg_img_window(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    let env = VutEnvironment::default();
    let drag_boundary = ui_root.0;

    commands.entity(drag_boundary).with_children(|root| {
        spawn_d2_svg_window(root, &env, drag_boundary);
    });
}

#[derive(Component)]
pub struct D2SvgWindow;

// VUT resize handles read left in logical pixels and fall back to zero for Auto.
// Resolve the initial right inset once the workspace has its actual size.
fn resolve_svg_window_position(
    mut windows: Query<(&mut Node, &ComputedNode, &ChildOf), With<D2SvgWindow>>,
    parents: Query<&ComputedNode>,
) {
    for (mut node, window, parent) in &mut windows {
        if node.position_type != PositionType::Absolute || node.right == Val::Auto {
            continue;
        }
        let Ok(boundary) = parents.get(parent.parent()) else {
            continue;
        };
        let scale = window.inverse_scale_factor();
        resolve_right_inset(
            &mut node,
            boundary.size().x * scale,
            window.size().x * scale,
        );
    }
}

fn resolve_right_inset(node: &mut Node, boundary_width: f32, width: f32) {
    let Val::Px(right) = node.right else { return };
    if boundary_width <= 0. || width <= 0. {
        return;
    }
    // Persistence may already have restored an explicit floating position.
    if node.left == Val::Auto {
        node.left = Val::Px((boundary_width - width - right).max(0.));
    }
    node.right = Val::Auto;
}

#[derive(Component)]
pub struct D2SvgViewportSlot {
    pub vb_x: f32,
    pub vb_y: f32,
    pub vb_w: f32,
    pub vb_h: f32,
    pub latest_svg: String,
}

#[derive(Component)]
pub struct D2SvgVectorNode;

#[derive(Component)]
pub struct D2SvgTextNode {
    pub orig_x: f32,
    pub orig_y: f32,
    pub orig_font_size: f32,
}

pub fn spawn_d2_svg_window(
    root: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    drag_boundary: Entity,
) {
    let vp_w = INITIAL_WIN_W - 24.0;
    let vp_h = INITIAL_WIN_H - 76.0;

    let entity = SubWindow::new("2D SVG", drag_boundary)
        .frosted(true)
        .state_key("win_d2_svg")
        .absolute()
        .right(Val::Px(24.0))
        .top(Val::Px(500.0))
        .width(Val::Px(INITIAL_WIN_W))
        .height(Val::Px(INITIAL_WIN_H))
        .flex_grow(0.0)
        .children((vut! {
        Column { pad_rem: 0.75, gap_rem: 0.5 }
        },))
        .spawn(root, env);

    root.commands()
        .entity(entity)
        .insert((ZIndex(20), D2SvgWindow));

    root.commands().entity(entity).with_children(|win| {
        win.spawn((
            D2SvgViewportSlot {
                vb_x: 0.0,
                vb_y: 0.0,
                vb_w: 1.0,
                vb_h: 1.0,
                latest_svg: String::new(),
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                top: Val::Px(46.0),
                width: Val::Px(vp_w),
                height: Val::Px(vp_h),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::WHITE),
            Pickable::IGNORE,
        ));

        // 新增：右上角浮動下載按鈕
        win.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(22.0),
                top: Val::Px(56.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.13, 0.17, 0.88)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
            ZIndex(25),
            Pickable::default(),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new("Download SVG"),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::WHITE),
                Pickable::IGNORE,
            ));
        })
        .observe(on_download_d2_svg_click);
    });
}

pub fn sync_d2_svg_on_window_resize(
    win_q: Query<&Node, (With<D2SvgWindow>, Changed<Node>)>,
    mut slot_q: Query<(&D2SvgViewportSlot, &mut Node), Without<D2SvgWindow>>,
    mut vec_q: Query<
        &mut Node,
        (
            With<D2SvgVectorNode>,
            Without<D2SvgWindow>,
            Without<D2SvgViewportSlot>,
        ),
    >,
    mut text_q: Query<
        (&D2SvgTextNode, &mut Node, &mut TextFont),
        (
            Without<D2SvgWindow>,
            Without<D2SvgViewportSlot>,
            Without<D2SvgVectorNode>,
        ),
    >,
    mut icon_q: Query<
        (&svg_img::D2SvgIconSlot, &mut Node),
        (
            Without<D2SvgWindow>,
            Without<D2SvgViewportSlot>,
            Without<D2SvgVectorNode>,
            Without<D2SvgTextNode>,
        ),
    >,
) {
    let Ok(win_node) = win_q.single() else {
        return;
    };
    let (Val::Px(win_w), Val::Px(win_h)) = (win_node.width, win_node.height) else {
        return;
    };

    let vp_w = (win_w - 24.0).max(40.0);
    let vp_h = (win_h - 76.0).max(40.0);

    let Ok((slot, mut slot_node)) = slot_q.single_mut() else {
        return;
    };
    slot_node.width = Val::Px(vp_w);
    slot_node.height = Val::Px(vp_h);

    let scale = (vp_w / slot.vb_w.max(1.0)).min(vp_h / slot.vb_h.max(1.0));
    let scaled_w = slot.vb_w * scale;
    let scaled_h = slot.vb_h * scale;
    let offset_x = (vp_w - scaled_w) * 0.5;
    let offset_y = (vp_h - scaled_h) * 0.5;

    for mut vec_node in &mut vec_q {
        vec_node.left = Val::Px(offset_x);
        vec_node.top = Val::Px(offset_y);
        vec_node.width = Val::Px(scaled_w);
        vec_node.height = Val::Px(scaled_h);
    }

    for (t, mut t_node, mut t_font) in &mut text_q {
        let size = t.orig_font_size * scale;
        let cx = offset_x + (t.orig_x - slot.vb_x) * scale;
        let cy = offset_y + (t.orig_y - slot.vb_y) * scale;
        t_font.font_size = FontSize::Px(size);
        t_node.left = Val::Px(cx);
        t_node.top = Val::Px(cy - size * 0.8);
    }

    for (icon, mut icon_node) in &mut icon_q {
        icon_node.left = Val::Px(offset_x + (icon.orig_x - slot.vb_x) * scale);
        icon_node.top = Val::Px(offset_y + (icon.orig_y - slot.vb_y) * scale);
        icon_node.width = Val::Px(icon.orig_w * scale);
        icon_node.height = Val::Px(icon.orig_h * scale);
    }
}

pub fn rebuild_d2_svg_stage(
    commands: &mut Commands,
    stage_entity: Entity,
    slot: &mut D2SvgViewportSlot,
    slot_node: &Node,
    children_q: &Query<&Children>,
    icon_channel: &svg_img::IconFetchChannel,
    original: &str,
    preview: &str,
    overlay: String,
) {
    let svg_str = if preview.is_empty() {
        original
    } else {
        preview
    };
    let doc = match roxmltree::Document::parse(svg_str) {
        Ok(doc) => doc,
        Err(err) => {
            warn!("Invalid D2 SVG: {err}");
            return;
        }
    };
    let diagram = diagram_svg(&doc);
    let smil_svg = d2_dash_svg_to_smil(diagram);

    info!("=== SMIL SVG ===\n{smil_svg}");
    let vector = match AnimatedVector::from_svg_str(&smil_svg) {
        Ok(v) => v,
        Err(e) => {
            warn!("D2 SVG parse failed: {e:?}");
            return;
        }
    };
    let (vb_x, vb_y, vb_w, vb_h) = inner_viewbox(diagram);
    let texts = extract_svg_texts(&doc);
    let mut imgs = svg_img::extract_svg_images(svg_str);
    if !overlay.is_empty() {
        imgs.push(svg_img::SvgImageItem {
            x: vb_x,
            y: vb_y,
            w: vb_w,
            h: vb_h,
            href: overlay,
        });
    }

    slot.vb_x = vb_x;
    slot.vb_y = vb_y;
    slot.vb_w = vb_w;
    slot.vb_h = vb_h;
    slot.latest_svg = original.to_string();

    if let Ok(children) = children_q.get(stage_entity) {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    let vp_w = match slot_node.width {
        Val::Px(w) => w,
        _ => INITIAL_WIN_W - 24.0,
    };
    let vp_h = match slot_node.height {
        Val::Px(h) => h,
        _ => INITIAL_WIN_H - 76.0,
    };
    let scale = (vp_w / vb_w.max(1.0)).min(vp_h / vb_h.max(1.0));
    let scaled_w = vb_w * scale;
    let scaled_h = vb_h * scale;
    let offset_x = (vp_w - scaled_w) * 0.5;
    let offset_y = (vp_h - scaled_h) * 0.5;

    let env = VutEnvironment::default();

    commands.entity(stage_entity).with_children(|stage| {
        let vec_entity = AnimatedVectorView::new(vector)
            .width(scaled_w)
            .height(scaled_h)
            .spawn(stage, &env);

        stage.commands().entity(vec_entity).insert((
            D2SvgVectorNode,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(offset_x),
                top: Val::Px(offset_y),
                width: Val::Px(scaled_w),
                height: Val::Px(scaled_h),
                ..default()
            },
            Pickable::IGNORE,
        ));

        for t in texts {
            let size = t.font_size * scale;
            let cx = offset_x + (t.x - vb_x) * scale;
            let cy = offset_y + (t.y - vb_y) * scale;
            let mut label = stage.spawn((
                D2SvgTextNode {
                    orig_x: t.x,
                    orig_y: t.y,
                    orig_font_size: t.font_size,
                },
                Text::new(t.content),
                TextFont {
                    font_size: FontSize::Px(size),
                    weight: if t.bold {
                        bevy::text::FontWeight::BOLD
                    } else {
                        bevy::text::FontWeight::NORMAL
                    },
                    style: if t.italic {
                        bevy::text::FontStyle::Italic
                    } else {
                        bevy::text::FontStyle::Normal
                    },
                    ..default()
                },
                TextColor(t.color),
                TextLayout::no_wrap(),
                UiTransform::from_translation(Val2::percent(t.anchor_offset, 0.)),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(cx),
                    top: Val::Px(cy - size * 0.8),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            if t.underline {
                label.insert(bevy::text::Underline);
            }
        }

        svg_img::spawn_svg_icon_slots(
            stage,
            icon_channel,
            imgs,
            vb_x,
            vb_y,
            offset_x,
            offset_y,
            scale,
        );
    });
}

fn on_toggle_d2_svg_window(
    _trigger: On<ToggleD2SvgWindow>,
    mut commands: Commands,
    win_q: Query<Entity, With<D2SvgWindow>>,
    ui_root: Res<UiRootEntity>,
) {
    if let Ok(win_entity) = win_q.single() {
        commands.entity(win_entity).despawn();
    } else {
        let env = VutEnvironment::default();
        commands.entity(ui_root.0).with_children(|root| {
            spawn_d2_svg_window(root, &env, ui_root.0);
        });
    }
}

fn on_download_d2_svg_click(mut click: On<PointerClick>, slot_q: Query<&D2SvgViewportSlot>) {
    click.propagate(false);

    let Ok(slot) = slot_q.single() else {
        return;
    };
    if slot.latest_svg.is_empty() {
        warn!("尚未產生可下載的 D2 SVG 內容");
        return;
    }

    trigger_svg_download("diagram.svg", &slot.latest_svg);
}

#[cfg(target_arch = "wasm32")]
fn trigger_svg_download(filename: &str, svg_content: &str) {
    use std::fmt::Write;
    use wasm_bindgen::JsCast;
    use web_sys::HtmlAnchorElement;

    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };

    let prefix = "data:image/svg+xml;charset=utf-8,";
    let mut href = String::with_capacity(prefix.len() + svg_content.len() * 2);
    href.push_str(prefix);

    for b in svg_content.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                href.push(b as char);
            }
            _ => {
                let _ = write!(href, "%{b:02X}");
            }
        }
    }

    if let Ok(el) = document.create_element("a") {
        if let Ok(anchor) = el.dyn_into::<HtmlAnchorElement>() {
            anchor.set_href(&href);
            anchor.set_download(filename);
            anchor.click();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn trigger_svg_download(filename: &str, svg_content: &str) {
    if let Err(err) = std::fs::write(filename, svg_content) {
        warn!("儲存 SVG 失敗：{err}");
    } else {
        info!("已將 SVG 儲存至本地檔案：{filename}");
    }
}

#[cfg(test)]
#[test]
fn first_svg_resize_keeps_the_floating_position() {
    use vut::docking::controls::{SubWindowResizeEdge, apply_window_resize_delta};
    let mut node = Node {
        position_type: PositionType::Absolute,
        right: Val::Px(24.),
        width: Val::Px(INITIAL_WIN_W),
        height: Val::Px(INITIAL_WIN_H),
        ..default()
    };
    resolve_right_inset(&mut node, 0., 0.);
    assert_eq!(node.left, Val::Auto);
    let mut restored = node.clone();
    restored.left = Val::Px(150.);
    resolve_right_inset(&mut restored, 1440., INITIAL_WIN_W);
    assert_eq!(restored.left, Val::Px(150.));
    assert_eq!(restored.right, Val::Auto);

    resolve_right_inset(&mut node, 1440., INITIAL_WIN_W);
    let size = Vec2::new(INITIAL_WIN_W, INITIAL_WIN_H);
    let delta = Vec2::splat(12.);
    apply_window_resize_delta(
        &mut node,
        size,
        Vec2::ONE,
        SubWindowResizeEdge::SouthEast,
        delta,
    );
    assert_eq!(node.left, Val::Px(892.));
    apply_window_resize_delta(
        &mut node,
        size + delta,
        Vec2::ONE,
        SubWindowResizeEdge::West,
        delta,
    );
    assert_eq!(node.left, Val::Px(904.));
}
