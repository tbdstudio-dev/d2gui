//! D2 forbids an edge between a grid (or one of its cells) and a descendant.
use super::{
    CanvasArrow, CanvasShape, D2Layout, LayoutSettings, action::CanvasAction, shape::ShapeKind,
};
use bevy::prelude::*;
use std::collections::HashMap;

fn layout(shape: &CanvasShape) -> Option<D2Layout> {
    match &shape.kind {
        ShapeKind::Basic(b) => b.layout.layout,
        _ => None,
    }
}

#[derive(Clone)]
pub(crate) struct GridRules<'a> {
    root: Option<D2Layout>,
    nodes: HashMap<&'a str, (Option<&'a str>, Option<D2Layout>)>,
}

impl<'a> GridRules<'a> {
    pub fn new(settings: LayoutSettings, shapes: impl Iterator<Item = &'a CanvasShape>) -> Self {
        Self {
            root: settings.layout,
            nodes: shapes
                .map(|s| (s.id.as_str(), (s.parent_id.as_deref(), layout(s))))
                .collect(),
        }
    }

    fn restricted_ancestor(&self, ancestor: &str, descendant: &str) -> bool {
        let Some(&(parent, own)) = self.nodes.get(ancestor) else {
            return false;
        };
        let parent_layout = parent.map_or(self.root, |id| self.nodes.get(id).and_then(|v| v.1));
        if own != Some(D2Layout::Grid) && parent_layout != Some(D2Layout::Grid) {
            return false;
        }
        // A sequence layout suppresses nested layout directives in generated D2.
        let mut current = Some(descendant);
        let mut found = false;
        for _ in 0..self.nodes.len() {
            let Some(id) = current else { break };
            let Some(&(next, kind)) = self.nodes.get(id) else {
                break;
            };
            if found && kind == Some(D2Layout::Sequence) {
                return false;
            }
            found |= id == ancestor;
            current = next;
        }
        found
    }

    pub fn forbidden(&self, a: &str, b: &str) -> bool {
        a != b
            && self.root != Some(D2Layout::Sequence)
            && (self.restricted_ancestor(a, b) || self.restricted_ancestor(b, a))
    }
}

pub(crate) fn conflict(a: &str, b: &str) -> String {
    format!(
        "Grid cannot connect {a} and {b} (container and descendant). Choose Hierarchical or remove this connection."
    )
}

// Validate before touching history, preview state, or the generated source.
pub(super) fn rejection(world: &mut World, action: &CanvasAction) -> Option<String> {
    use CanvasAction::*;
    match action {
        Import(graph) => return graph.grid_error(),
        Connect(_) | SetParent(..) | Layout(_) | DeleteShape(_) => {}
        PreviewShape(e, next) if layout(world.get::<CanvasShape>(*e)?) != layout(next) => {}
        PreviewArrow(e, next) if world.get::<CanvasArrow>(*e)?.nodes != next.nodes => {}
        _ => return None,
    }
    let root = world
        .query::<&LayoutSettings>()
        .single(world)
        .copied()
        .unwrap_or_default();
    let mut shapes = world.query::<&CanvasShape>();
    let mut arrows = world.query::<&CanvasArrow>();
    let before = GridRules::new(root, shapes.iter(world));
    let mut after = before.clone();
    match action {
        Connect(nodes) | PreviewArrow(_, CanvasArrow { nodes, .. }) => {
            return nodes.windows(2).find_map(|p| {
                let (a, b) = (&p[0].shape_id, &p[1].shape_id);
                before.forbidden(a, b).then(|| conflict(a, b))
            });
        }
        Layout(settings) => after.root = settings.layout,
        PreviewShape(e, shape) => {
            after
                .nodes
                .get_mut(world.get::<CanvasShape>(*e)?.id.as_str())?
                .1 = layout(shape)
        }
        SetParent(e, parent) => {
            after
                .nodes
                .get_mut(world.get::<CanvasShape>(*e)?.id.as_str())?
                .0 = parent.as_deref()
        }
        DeleteShape(e) => {
            let shape = world.get::<CanvasShape>(*e)?;
            after.nodes.remove(shape.id.as_str());
            for (parent, _) in after.nodes.values_mut() {
                if *parent == Some(shape.id.as_str()) {
                    *parent = shape.parent_id.as_deref();
                }
            }
        }
        _ => return None,
    }
    for arrow in arrows.iter(world) {
        for pair in arrow.nodes.windows(2) {
            let (a, b) = (&pair[0].shape_id, &pair[1].shape_id);
            if after.forbidden(a, b) && !before.forbidden(a, b) {
                return Some(conflict(a, b));
            }
        }
    }
    None
}

#[derive(Resource, Default)]
pub(crate) struct GridWarning(pub String, pub f32);

#[derive(Component)]
struct GridTip;

pub(super) fn install(app: &mut App) {
    app.init_resource::<GridWarning>()
        .add_systems(Startup, spawn_tip)
        .add_systems(Update, update_tip.after(super::arrow::detect_arrow_click));
}

fn spawn_tip(mut commands: Commands, root: Res<crate::ui::UiRootEntity>) {
    commands.spawn((
        GridTip,
        ChildOf(root.0),
        Visibility::Hidden,
        GlobalZIndex(900),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(320.),
            max_width: Val::Percent(92.),
            padding: UiRect::all(Val::Px(10.)),
            border_radius: BorderRadius::all(Val::Px(6.)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.27, 0.06, 0.09)),
        Text::new(""),
        TextColor(Color::WHITE),
        TextLayout::linebreak(bevy::text::LineBreak::WordOrCharacter),
        TextFont {
            font_size: bevy::text::FontSize::Px(14.),
            ..default()
        },
    ));
}
fn update_tip(
    time: Res<Time>,
    hover: Res<super::arrow::CanvasHover>,
    mut warning: ResMut<GridWarning>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut tip: Query<(&mut Text, &mut Node, &mut Visibility, &ComputedNode), With<GridTip>>,
) {
    let (Ok(win), Ok((mut text, mut node, mut vis, size))) = (window.single(), tip.single_mut())
    else {
        return;
    };
    warning.1 = (warning.1 - time.delta_secs()).max(0.);
    let msg = if hover.blocked {
        "Grid cannot connect a container to its own descendants. Choose another target."
    } else if warning.1 > 0. {
        warning.0.as_str()
    } else {
        *vis = Visibility::Hidden;
        return;
    };
    if text.0 != msg {
        text.0 = msg.to_owned();
    }
    *vis = Visibility::Inherited;
    let p = win.cursor_position().unwrap_or(win.size() * 0.5);
    let height = (size.size().y * size.inverse_scale_factor()).max(84.);
    node.left = Val::Px((p.x + 16.).min(win.width() - 332.).max(0.));
    node.top = Val::Px(if p.y + height + 22. > win.height() {
        (p.y - height - 12.).max(0.)
    } else {
        p.y + 18.
    });
}
