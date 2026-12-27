mod geometry;
mod render;
mod routes;
pub(crate) use routes::{ArrowRoutes, route_arrows};
mod style;

pub(crate) use render::update_and_draw_canvas_arrows;
pub use style::{ArrowDirection, ArrowStyle};

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use std::collections::HashMap;
use std::fmt;

use super::{CanvasShape, CanvasToolMode};
use crate::ui::dropdown::{DropdownPortal, is_cursor_over_dropdown};
use crate::windows::{ActiveModalGuard, safe_despawn};
use geometry::cursor_world;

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
    pub delete_material: Handle<ColorMaterial>,
    pub hover_material: Handle<ColorMaterial>,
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
        delete_material: materials.add(ColorMaterial::from_color(DELETE_COLOR)),
        hover_material: materials.add(ColorMaterial::from_color(HOVER_COLOR)),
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
    let count = arrow.nodes.len().saturating_sub(1);
    spawn_visuals(
        commands,
        assets,
        count,
        arrow.label.clone().unwrap_or_default(),
        arrow,
    )
}

pub(super) fn spawn_visuals(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    seg_count: usize,
    label: String,
    arrow: impl Bundle,
) -> Entity {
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
            Text2d::new(label),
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
        |despawn: On<Despawn<ArrowHeadVisual>>,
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

#[derive(Component)]
pub(crate) struct DeletePicker;

pub(crate) const DELETE_COLOR: Color = Color::srgb(1., 0.25, 0.28);
pub(crate) const HOVER_COLOR: Color = Color::srgb(0.18, 0.86, 1.);
#[derive(Component)]
#[require(Hovered)]
pub(crate) struct ArrowOption(pub Entity);
#[derive(Resource, Default)]
pub(crate) struct CanvasHover {
    pub arrow: Option<Entity>,
    pub shape: Option<Entity>,
    pub blocked: bool,
    pub on_canvas: bool,
    pub overlapping: Vec<Entity>,
}

pub(crate) fn detect_arrow_click(
    buttons: Res<ButtonInput<MouseButton>>,
    mode: Res<CanvasToolMode>,
    modal_guard: ActiveModalGuard,
    dropdown_q: Query<(&Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    options: Query<(&ArrowOption, &Hovered)>,
    windows: Query<
        (&ComputedNode, &UiGlobalTransform, &InheritedVisibility),
        Or<(
            With<vut::docking::window::SubWindowState>,
            With<crate::ui::TopBar>,
            With<crate::ui::hand::HandControl>,
        )>,
    >,
    root: Query<&super::LayoutSettings>,
    routes: Res<ArrowRoutes>,
    locked: Query<(), With<super::action::boards::InheritedBoard>>,
    mut hover: ResMut<CanvasHover>,
    shapes: Query<(Entity, &Transform, &CanvasShape)>,
    mut commands: Commands,
) {
    *hover = default();
    if modal_guard.is_any_open() {
        hover.arrow = options
            .iter()
            .find(|(_, state)| state.get())
            .map(|(item, _)| item.0);
        return;
    }
    let Ok(win) = window_q.single() else { return };
    let Some(point) = win.physical_cursor_position() else {
        return;
    };
    let over_window = windows
        .iter()
        .any(|(node, tf, vis)| vis.get() && node.contains_point(*tf, point));
    if over_window || is_cursor_over_dropdown(win, &dropdown_q) {
        return;
    }
    let Some(cursor) = cursor_world(&window_q, &camera_q) else {
        return;
    };
    hover.on_canvas = true;
    let shape = shapes
        .iter()
        .filter(|(_, tf, sh)| {
            (cursor - tf.translation.truncate())
                .abs()
                .cmple(sh.size * 0.5)
                .all()
        })
        .max_by(|(_, a, _), (_, b, _)| a.translation.z.total_cmp(&b.translation.z));
    if let Some((entity, _, sh)) = shape {
        hover.shape = Some(entity);
        if let CanvasToolMode::ConnectArrow(active) = &*mode {
            if let Some(&last) = active.last()
                && let Ok((_, _, from)) = shapes.get(last)
            {
                let rules = super::grid::GridRules::new(
                    root.single().copied().unwrap_or_default(),
                    shapes.iter().map(|(_, _, s)| s),
                );
                hover.blocked = rules.forbidden(&from.id, &sh.id);
            }
            return;
        }
        if locked.contains(entity) {
            hover.shape = None;
        }
        if !sh.is_container() {
            return;
        }
    }
    // Connecting targets shapes only, including containers behind existing edges.
    if matches!(*mode, CanvasToolMode::ConnectArrow(_)) {
        return;
    }
    let mut hits = routes.hits(cursor);
    hits.retain(|e| !locked.contains(*e));
    hover.arrow = hits.first().copied();
    if hover.arrow.is_some() {
        hover.shape = None;
    }
    if *mode == CanvasToolMode::Delete {
        if hits.len() > 1 {
            hover.overlapping = hits;
        }
        return;
    }
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    match hits.as_slice() {
        [] => {}
        [entity] => commands.trigger(OpenArrowEditorEvent(*entity)),
        _ => commands.trigger(ChooseArrowEvent(hits)),
    }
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
    let folded = arrow(vec![a.clone(), b, a.clone()]);
    let loops = arrow(vec![a.clone(), a.clone(), a]);
    world.init_resource::<ArrowRoutes>();
    world.run_system_once(route_arrows).unwrap();
    let routes = world.resource::<ArrowRoutes>();
    for (key, route) in &routes.paths {
        let routes::Route::Straight(s, e) = route else {
            if let routes::Route::Loop(pts) = route {
                assert_eq!(routes.hits((pts[2] + pts[3]) * 0.5), vec![loops]);
            }
            continue;
        };
        assert_eq!(routes.hits((*s + *e) * 0.5), vec![key.0]);
        assert_eq!(s.x > e.x, key == &(folded, 1));
    }
    assert_eq!(routes.paths.len(), 5);
    assert!(routes.paths.contains_key(&(simple, 0)));
    assert!(routes.hits(Vec2::new(0., 40.)).is_empty());
}

#[test]
fn crossing_hits_prefer_nearest_and_list_a_chain_only_once() {
    use routes::Route::Straight;
    let mut world = World::new();
    let a = world.spawn_empty().id();
    let b = world.spawn_empty().id();
    let mut routes = ArrowRoutes::default();
    let x = Vec2::X * 50.;
    let y = Vec2::Y * 50.;
    routes.paths.insert((a, 0), Straight(-x, x));
    routes.paths.insert((a, 1), Straight(x, -x));
    routes.paths.insert((b, 0), Straight(-y, y));
    assert_eq!(routes.hits(Vec2::new(1., 6.)), vec![b, a]);
    assert_eq!(routes.hits(Vec2::new(6., 1.)), vec![a, b]);
    assert_eq!(routes.hits(Vec2::new(20., 1.)), vec![a]);
}

#[test]
fn picker_hover_previews_only_the_current_row() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.init_resource::<ButtonInput<MouseButton>>();
    world.init_resource::<CanvasHover>();
    world.init_resource::<CanvasToolMode>();
    world.init_resource::<ArrowRoutes>();
    world.spawn(crate::windows::BlockingModal);
    let a = world.spawn_empty().id();
    let b = world.spawn_empty().id();
    let first = world.spawn(ArrowOption(a)).id();
    let second = world.spawn(ArrowOption(b)).id();
    for expected in [Some(a), Some(b), None] {
        world.entity_mut(first).insert(Hovered(expected == Some(a)));
        world
            .entity_mut(second)
            .insert(Hovered(expected == Some(b)));
        world.run_system_once(detect_arrow_click).unwrap();
        assert_eq!(world.resource::<CanvasHover>().arrow, expected);
    }
}
