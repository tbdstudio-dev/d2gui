//! A live preview targets a specific entity. Once committed, an edit only
//! needs the old connection and its slot in the rolling document.
use super::*;
use std::collections::{HashMap, HashSet};

impl History {
    pub(in crate::canvas::action) fn track_arrow(&mut self, world: &World, entity: Entity) {
        self.pending_arrows
            .entry(entity)
            .or_insert_with(|| world.get::<CanvasArrow>(entity).cloned());
    }

    pub(in crate::canvas::action) fn track_new_arrow(&mut self, entity: Entity) {
        self.pending_arrows.insert(entity, None);
    }
}

pub(super) fn commit(
    world: &World,
    pending: &mut HashMap<Entity, Option<CanvasArrow>>,
    arrows: &mut Vec<ArrowData>,
) -> Vec<Edit<ArrowData>> {
    let mut used = HashSet::new();
    let mut edits = Vec::new();
    for (entity, original) in pending.drain() {
        let next = world.get::<CanvasArrow>(entity).map(ArrowData::from);
        let range = match original {
            Some(original) => {
                let old = ArrowData::from(&original);
                if next.as_ref() == Some(&old) {
                    continue;
                }
                let Some(index) = arrows
                    .iter()
                    .enumerate()
                    .find_map(|(i, a)| (a == &old && used.insert(i)).then_some(i))
                else {
                    // Deleting a shape already collected its incident connections.
                    debug_assert!(next.is_none());
                    continue;
                };
                index..index + 1
            }
            None => arrows.len()..arrows.len(),
        };
        edits.push(Edit {
            range,
            values: next.into_iter().collect(),
        });
    }
    // Apply replacements before a removal so the original slots stay valid.
    edits.sort_by_key(|e| e.values.is_empty());
    for edit in &mut edits {
        edit.exchange(arrows);
    }
    edits
}

fn matches(arrow: &CanvasArrow, data: &ArrowData) -> bool {
    arrow.direction == data.direction
        && arrow.label == data.label
        && arrow.style == data.style
        && arrow
            .nodes
            .iter()
            .map(|node| &node.shape_id)
            .eq(&data.shape_ids)
}

pub(super) fn restore(world: &mut World, edit: &Edit<ArrowData>, arrows: &[ArrowData]) {
    let next = arrows[edit.range.clone()].first();
    if let Some(previous) = edit.values.first() {
        // Inherited connections can be identical to an editable local one.
        let entity = world
            .query_filtered::<(Entity, &CanvasArrow), Without<boards::InheritedBoard>>()
            .iter(world)
            .find_map(|(e, a)| matches(a, previous).then_some(e))
            .expect("local connection in the current document");
        if let Some(next) = next
            && previous.shape_ids == next.shape_ids
        {
            let mut arrow = world.get_mut::<CanvasArrow>(entity).unwrap();
            arrow.label.clone_from(&next.label);
            arrow.style.clone_from(&next.style);
            arrow.direction = next.direction;
            return;
        }
        world.despawn(entity);
    }
    if let Some(next) = next {
        let ids = next
            .shape_ids
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    shape::lookup(world, id).expect("arrow endpoint"),
                )
            })
            .collect();
        world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
            document_io::spawn_arrow(&mut world.commands(), &assets, &ids, next.clone());
        });
        world.flush();
    }
}
