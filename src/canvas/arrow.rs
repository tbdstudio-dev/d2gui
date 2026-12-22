mod geometry;
mod render;
mod style;

pub use render::update_and_draw_canvas_arrows;
pub use style::{ArrowDirection, ArrowStyle};

use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use std::collections::HashMap;
use std::fmt;

use super::{CanvasShape, CanvasToolMode};
use crate::ui::dropdown::{DropdownPortal, is_cursor_over_dropdown};
use crate::windows::{ActiveModalGuard, safe_despawn};
use geometry::{cursor_world, dist_to_seg, seg_ends, self_loop_pts};

#[derive(Event, Debug, Clone, Copy)]
pub struct OpenArrowEditorEvent(pub Entity);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrowNode {
    pub entity: Entity,
    pub shape_id: String,
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct CanvasArrow {
    pub nodes: Vec<ArrowNode>,
    pub label: Option<String>,
    pub direction: ArrowDirection,
    pub style: ArrowStyle,
}

impl fmt::Display for CanvasArrow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.nodes.len() < 2 {
            return Ok(());
        }
        let sep = format!(" {} ", self.direction.as_d2_str());
        let chain = self
            .nodes
            .iter()
            .map(|n| n.shape_id.as_str())
            .collect::<Vec<_>>()
            .join(&sep);

        let label_part = match &self.label {
            Some(lbl) if !lbl.trim().is_empty() => {
                let escaped = lbl.trim().replace('"', "\\\"");
                format!(": \"{escaped}\"")
            }
            _ => String::new(),
        };

        if self.style.is_empty() {
            write!(f, "{chain}{label_part}")
        } else {
            writeln!(f, "{chain}{label_part} {{")?;
            self.style.write_d2_fields(f, "  ")?;
            write!(f, "}}")
        }
    }
}

#[derive(Component)]
pub struct ArrowHeadVisual(pub Vec<Entity>);

#[derive(Component)]
pub struct ArrowLabelVisual(pub Entity);

#[derive(Component)]
pub struct ArrowLineVisual(pub Vec<Entity>);

#[derive(Resource)]
pub struct ArrowHeadAssets {
    pub mesh: Handle<Mesh>,
    pub line_mesh: Handle<Mesh>,
    pub material: Handle<ColorMaterial>,
    pub selected_material: Handle<ColorMaterial>,
    pub custom_materials: HashMap<String, Handle<ColorMaterial>>,
}

impl ArrowHeadAssets {
    pub fn get_or_insert_color(
        &mut self,
        hex: &str,
        color: Color,
        materials: &mut Assets<ColorMaterial>,
    ) -> Handle<ColorMaterial> {
        self.custom_materials
            .entry(hex.to_string())
            .or_insert_with(|| materials.add(ColorMaterial::from_color(color)))
            .clone()
    }
}

pub fn setup_arrow_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let tri = Triangle2d::new(Vec2::ZERO, Vec2::new(-12.0, 6.0), Vec2::new(-12.0, -6.0));
    commands.insert_resource(ArrowHeadAssets {
        mesh: meshes.add(tri),
        line_mesh: meshes.add(Rectangle::new(1.0, 1.0)),
        material: materials.add(ColorMaterial::from_color(Color::srgb(0.88, 0.92, 0.98))),
        selected_material: materials.add(ColorMaterial::from_color(Color::srgb(1.0, 0.80, 0.20))),
        custom_materials: HashMap::new(),
    });
}
pub fn spawn_canvas_arrow(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    nodes: Vec<ArrowNode>,
    label: Option<String>,
) -> Entity {
    spawn_styled_arrow(
        commands,
        assets,
        CanvasArrow {
            nodes,
            label,
            direction: default(),
            style: default(),
        },
    )
}

pub(super) fn spawn_styled_arrow(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    arrow: CanvasArrow,
) -> Entity {
    let seg_count = arrow.nodes.len().saturating_sub(1);
    let heads = (0..seg_count * 2)
        .map(|_| {
            commands
                .spawn((
                    Mesh2d(assets.mesh.clone()),
                    MeshMaterial2d(assets.material.clone()),
                    Transform::from_xyz(0.0, 0.0, 2.0),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ))
                .id()
        })
        .collect();

    let lines = (0..seg_count * 4)
        .map(|_| {
            commands
                .spawn((
                    Mesh2d(assets.line_mesh.clone()),
                    MeshMaterial2d(assets.material.clone()),
                    Transform::from_xyz(0.0, 0.0, 1.0),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ))
                .id()
        })
        .collect();

    let lbl_ent = commands
        .spawn((
            Text2d::new(arrow.label.clone().unwrap_or_default()),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(Color::srgb(0.95, 0.96, 1.0)),
            Transform::from_xyz(0.0, 0.0, 3.0),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .id();

    let arrow_ent = commands
        .spawn((
            arrow,
            ArrowHeadVisual(heads),
            ArrowLabelVisual(lbl_ent),
            ArrowLineVisual(lines),
        ))
        .id();

    commands.entity(arrow_ent).observe(
        |despawn: On<Despawn<CanvasArrow>>,
         mut cmds: Commands,
         h_q: Query<&ArrowHeadVisual>,
         l_q: Query<&ArrowLabelVisual>,
         ln_q: Query<&ArrowLineVisual>| {
            if let Ok(h) = h_q.get(despawn.entity) {
                for &e in &h.0 {
                    safe_despawn(&mut cmds, e);
                }
            }
            if let Ok(l) = l_q.get(despawn.entity) {
                safe_despawn(&mut cmds, l.0);
            }
            if let Ok(ln) = ln_q.get(despawn.entity) {
                for &e in &ln.0 {
                    safe_despawn(&mut cmds, e);
                }
            }
        },
    );

    arrow_ent
}

#[derive(Event)]
pub(crate) struct ChooseArrowEvent(pub Vec<Entity>);

pub fn detect_arrow_click(
    buttons: Res<ButtonInput<MouseButton>>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    dropdown_q: Query<(&Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    arrows: Query<(Entity, &CanvasArrow)>,
    shapes: Query<(&Transform, &CanvasShape)>,
    mut commands: Commands,
) {
    if modal_guard.is_any_open() {
        return;
    }
    if *mode != CanvasToolMode::SelectAndDrag || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    if let Ok(win) = window_q.single() {
        if is_cursor_over_dropdown(win, &dropdown_q) {
            return;
        }
    }
    let Some(cursor) = cursor_world(&window_q, &camera_q) else {
        return;
    };

    // Shapes handle their own clicks and drags, even when an edge runs behind them.
    if shapes.iter().any(|(tf, sh)| {
        !sh.is_container()
            && (cursor - tf.translation.truncate())
                .abs()
                .cmple(sh.size * 0.5)
                .all()
    }) {
        return;
    }
    let hits = arrows_at(cursor, arrows.iter(), &shapes);
    match hits.as_slice() {
        [] => {}
        [entity] => commands.trigger(OpenArrowEditorEvent(*entity)),
        _ => commands.trigger(ChooseArrowEvent(hits)),
    }
}

fn arrows_at<'a>(
    cursor: Vec2,
    arrows: impl Iterator<Item = (Entity, &'a CanvasArrow)>,
    shapes: &Query<(&Transform, &CanvasShape)>,
) -> Vec<Entity> {
    const HIT_RADIUS: f32 = 8.;
    let mut hits = Vec::new();
    for (entity, arrow) in arrows {
        let mut nearest = f32::INFINITY;
        let mut loop_idx = 0;
        for pair in arrow.nodes.windows(2) {
            let (a, b) = (pair[0].entity, pair[1].entity);
            if a == b {
                if let Ok((tf, sh)) = shapes.get(a) {
                    for seg in self_loop_pts(tf, sh, loop_idx).windows(2) {
                        nearest = nearest.min(dist_to_seg(cursor, seg[0], seg[1]));
                    }
                    loop_idx += 1;
                }
            } else {
                loop_idx = 0;
                if let (Ok(start), Ok(end)) = (shapes.get(a), shapes.get(b))
                    && let Some((s, e)) = seg_ends(start, end)
                {
                    nearest = nearest.min(dist_to_seg(cursor, s, e));
                }
            }
        }
        // A chain can pass through the same point more than once.
        if nearest <= HIT_RADIUS {
            hits.push((nearest, entity));
        }
    }
    hits.sort_by(|(d, a), (e, b)| d.total_cmp(e).then(a.cmp(b)));
    hits.into_iter().map(|(_, entity)| entity).collect()
}

#[cfg(test)]
#[test]
fn overlapping_chains_are_pickable_once_each() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let mut node = |id: &str, x: f32| {
        let entity = world
            .spawn((
                CanvasShape::new(id.into(), id.into(), default()),
                Transform::from_xyz(x, 0., 0.),
            ))
            .id();
        ArrowNode {
            entity,
            shape_id: id.into(),
        }
    };
    let a = node("a", -150.);
    let b = node("b", 150.);
    let mut arrow = |nodes| {
        world
            .spawn(CanvasArrow {
                nodes,
                label: None,
                direction: default(),
                style: default(),
            })
            .id()
    };
    let simple = arrow(vec![a.clone(), b.clone()]);
    let folded = arrow(vec![a.clone(), b, a]);
    world
        .run_system_once(
            move |arrows: Query<(Entity, &CanvasArrow)>,
                  shapes: Query<(&Transform, &CanvasShape)>| {
                let hits = arrows_at(Vec2::ZERO, arrows.iter(), &shapes);
                assert_eq!(hits.len(), 2);
                assert!(hits.contains(&simple) && hits.contains(&folded));
                assert!(arrows_at(Vec2::new(0., 20.), arrows.iter(), &shapes).is_empty());
                assert_eq!(
                    arrows_at(
                        Vec2::ZERO,
                        arrows.iter().filter(|(e, _)| *e == simple),
                        &shapes
                    ),
                    vec![simple]
                );
            },
        )
        .unwrap();
}
