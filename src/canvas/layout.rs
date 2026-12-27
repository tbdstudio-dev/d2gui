//! Browser-only canvas coordinates, independent of D2 text and SVG layout.
use super::{
    CanvasShape,
    action::{
        DragState, History,
        boards::Boards,
    },
};
use bevy::prelude::*;
use std::collections::BTreeMap;

#[cfg(target_arch = "wasm32")]
const KEY: &str = "vut_canvas_layout_v1";

type Positions = BTreeMap<String, [f32; 3]>;

#[derive(Resource, Default)]
pub(super) struct Layout(Positions);

impl Layout {
    fn decode(json: &str) -> Self {
        Self(serde_json::from_str(json).unwrap_or_default())
    }

    fn apply(&self, shapes: &mut Query<(&CanvasShape, &mut Transform)>) {
        for (shape, mut transform) in shapes {
            if let Some(&position) = self.0.get(&shape.id) {
                let pos = Vec3::from_array(position);
                if pos.is_finite() {
                    transform.translation = pos;
                }
            }
        }
    }
}

pub(super) fn restore(
    mut commands: Commands,
    mut boards: ResMut<Boards>,
    mut shapes: Query<(&CanvasShape, &mut Transform)>,
) {
    #[cfg(target_arch = "wasm32")]
    let saved = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(KEY).ok().flatten());
    #[cfg(not(target_arch = "wasm32"))]
    let saved: Option<String> = None;

    let layout = saved.as_deref().map(Layout::decode).unwrap_or_default();
    layout.apply(&mut shapes);
    if boards.kind.is_some() {
        boards
            .board_positions
            .extend(layout.0.iter().filter_map(|(id, xyz)| {
                let pos = Vec3::from_array(*xyz);
                pos.is_finite().then(|| (id.clone(), pos))
            }));
    }
    commands.insert_resource(layout);
    commands.queue(super::container::fit);
}

pub(super) fn save(
    history: Res<History>,
    boards: Res<Boards>,
    drag: Res<DragState>,
    shapes: Query<(&CanvasShape, &Transform)>,
    mut layout: ResMut<Layout>,
) {
    // A drag updates Transform every frame, but only its final action changes history.
    if layout.is_added() || !history.is_changed() || history.is_previewing() || drag.0.is_some() {
        return;
    }
    let mut positions: Positions = shapes
        .iter()
        .map(|(s, t)| (s.id.clone(), t.translation.to_array()))
        .collect();
    if boards.kind.is_some() && boards.active < boards.pages.len() {
        for (id, pos) in &boards.board_positions {
            positions
                .entry(id.clone())
                .or_insert_with(|| pos.to_array());
        }
    }
    if layout.0 == positions {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
            return;
        };
        let Ok(json) = serde_json::to_string(&positions) else {
            return;
        };
        if let Err(err) = storage.set_item(KEY, &json) {
            warn!("Unable to save canvas layout: {err:?}");
            return;
        }
    }
    layout.0 = positions;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{CanvasToolMode, action::CanvasAction, import, setup_arrow_assets};
    use crate::windows::d2_source_code::D2SourceState;
    use bevy::ecs::system::RunSystemOnce;

    fn scene() -> World {
        let mut w = World::new();
        w.init_resource::<History>();
        w.init_resource::<DragState>();
        w.init_resource::<CanvasToolMode>();
        w.init_resource::<D2SourceState>();
        w.init_resource::<Assets<Mesh>>();
        w.init_resource::<Assets<ColorMaterial>>();
        w.run_system_once(crate::canvas::setup_shape_assets)
            .unwrap();
        w.run_system_once(setup_arrow_assets).unwrap();
        CanvasAction::Import(import::parse("a: A").unwrap()).apply(&mut w);
        w
    }

    #[test]
    fn earlier_boards_keep_later_shapes_in_saved_layout() {
        use crate::canvas::action::boards::{Edit, Kind};
        for kind in Kind::ALL {
            let mut w = scene();
            w.init_resource::<Layout>();
            let mut last = Schedule::default();
            last.add_systems(save);
            last.run(&mut w);
            let keyword = kind.keyword();
            CanvasAction::Import(
                import::parse(&format!(
                    "a: A\n{keyword}: {{first: {{b: B}}; second: {{c: C}}}}"
                ))
                .unwrap(),
            )
            .apply(&mut w);
            CanvasAction::Board(Edit::Select(2)).apply(&mut w);
            let from = w
                .query::<(&CanvasShape, &Transform)>()
                .iter(&w)
                .find(|(s, _)| s.id == "c")
                .unwrap()
                .1
                .translation
                .truncate();
            let to = Vec2::new(220., -75.);
            CanvasAction::Move {
                id: "c".into(),
                from,
                to,
            }
            .apply(&mut w);
            CanvasAction::Board(Edit::Select(0)).apply(&mut w);
            last.run(&mut w);
            let saved = &w.resource::<Layout>().0;
            assert_eq!(Vec3::from_array(saved["c"]).truncate(), to);
        }
    }

    #[test]
    fn saved_coordinates_follow_moves_undo_redo_and_deletion() {
        let mut w = scene();
        w.init_resource::<Layout>();
        let mut last = Schedule::default();
        last.add_systems(save);
        last.run(&mut w);
        let (entity, tf) = w
            .query_filtered::<(Entity, &Transform), With<CanvasShape>>()
            .single(&w)
            .unwrap();
        let from = tf.translation.truncate();
        let to = Vec2::new(91.5, -23.);
        CanvasAction::Move {
            id: "a".into(),
            from,
            to,
        }
        .apply(&mut w);
        last.run(&mut w);
        let saved = serde_json::to_string(&w.resource::<Layout>().0).unwrap();
        let mut reloaded = scene();
        let layout = Layout::decode(&saved);
        reloaded
            .run_system_once(move |mut shapes: Query<(&CanvasShape, &mut Transform)>| {
                layout.apply(&mut shapes)
            })
            .unwrap();
        assert_eq!(
            reloaded
                .query_filtered::<&Transform, With<CanvasShape>>()
                .single(&reloaded)
                .unwrap()
                .translation,
            to.extend(10.)
        );
        CanvasAction::Undo.apply(&mut w);
        last.run(&mut w);
        assert_eq!(w.resource::<Layout>().0["a"], from.extend(10.).to_array());
        CanvasAction::Redo.apply(&mut w);
        last.run(&mut w);
        assert_eq!(w.resource::<Layout>().0["a"], to.extend(10.).to_array());
        CanvasAction::DeleteShape(entity).apply(&mut w);
        last.run(&mut w);
        assert!(w.resource::<Layout>().0.is_empty());
    }

    #[test]
    fn missing_or_corrupt_positions_keep_the_import_layout() {
        let mut w = scene();
        for raw in ["", "bad json", r#"{"other":[100,100,20]}"#] {
            let layout = Layout::decode(raw);
            w.run_system_once(move |mut shapes: Query<(&CanvasShape, &mut Transform)>| {
                layout.apply(&mut shapes)
            })
            .unwrap();
            assert_eq!(
                w.query_filtered::<&Transform, With<CanvasShape>>()
                    .single(&w)
                    .unwrap()
                    .translation,
                Vec3::new(0., 20., 10.)
            );
        }
    }
}
