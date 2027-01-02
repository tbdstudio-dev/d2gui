//! One materialized document at the cursor. Each adjacent action points away
//! from it. Crossing an action reverses it, so only one side of each edit is stored.
use super::*;
use crate::canvas::document::{ArrowData, ShapeData};

mod arrows;
mod shapes;

pub(super) enum ShapeEdit {
    Add(String),
    Delete(String),
    Update,
}

const LIMIT: usize = 100;

#[derive(Resource, Default)]
pub(crate) struct History {
    // Only the live modal needs ECS handles. No Entity enters the action stack.
    pending_arrows: std::collections::HashMap<Entity, Option<CanvasArrow>>,
    shape_preview: bool,
    initialized: bool,
    pub(super) affected: std::collections::HashSet<String>,
    pub(super) cursor: usize,
    actions: std::collections::VecDeque<Changes>,
    base: CanvasDocument,
}

impl History {
    pub fn is_previewing(&self) -> bool {
        self.shape_preview || !self.pending_arrows.is_empty()
    }

    pub(super) fn can_redo(&self) -> bool {
        self.cursor < self.actions.len()
    }

    // Switching pages doesn't consume an undo step. Exchange each adjacent
    // action in place to read its destination, then restore the cursor.
    pub(super) fn navigate(&mut self, current: CanvasDocument) {
        for i in self.cursor.saturating_sub(1)..(self.cursor + 1).min(self.actions.len()) {
            self.actions[i].exchange(&mut self.base);
            let replacement = Changes::between(&current, &self.base);
            self.actions[i].exchange(&mut self.base);
            self.actions[i] = replacement;
        }
        self.base = current;
    }

    pub(super) fn board_metadata(&mut self, boards: boards::Boards, source: String) {
        let changes = Changes {
            boards: boards::BoardChanges::between(&boards, &self.base.boards),
            source: TextEdit::between(&source, &self.base.source),
            ..default()
        };
        self.base.source = source;
        self.base.boards = boards;
        self.push(changes);
    }

    pub(super) fn record_after(&mut self, after: CanvasDocument) {
        if self.base == after {
            return;
        }
        let before = std::mem::replace(&mut self.base, after);
        self.push(Changes::between(&self.base, &before));
    }

    // Settings can change the generated source and one board page. Renderer
    // options belong to the root even when the user is viewing a child page.
    pub(super) fn commit_settings(&mut self, world: &mut World, root_config: bool) {
        let doc = &mut self.base;
        let layout = world.query::<&LayoutSettings>().iter(world).next().copied();
        let vars = world.query::<&CanvasVars>().iter(world).next();
        let mut changes = Changes::default();
        if doc.layout != layout {
            changes.layout = Some(std::mem::replace(&mut doc.layout, layout));
        }
        if doc.vars.as_ref() != vars {
            changes.vars = Some(std::mem::replace(&mut doc.vars, vars.cloned()));
        }
        if doc.boards.kind.is_some() {
            let index = if root_config { 0 } else { doc.boards.active };
            let previous = &mut doc.boards.page_mut(index).code;
            let mut boards = world.resource_mut::<boards::Boards>();
            let current = &boards.page_mut(index).code;
            if let Some(edit) = TextEdit::between(current, previous) {
                changes.page = Some((index, edit));
                previous.clone_from(current);
            }
        }
        let code = &world.resource::<D2SourceState>().code;
        changes.source = TextEdit::between(code, &doc.source);
        if changes.source.is_some() {
            doc.source.clone_from(code);
        }
        if changes.layout.is_some()
            || changes.vars.is_some()
            || changes.page.is_some()
            || changes.source.is_some()
        {
            self.push(changes);
        }
    }

    // The first drag can arrive before the lazy base is initialized.
    pub(super) fn move_shape(&mut self, world: &mut World, id: &str, from: Vec2, to: Vec2) {
        if !self.initialized && container::move_to(world, id, from).is_none() {
            return;
        }
        self.prepare_edit(world);
        if container::move_to(world, id, to).is_none() {
            return;
        }
        let mut changes = Changes::default();
        for (i, item) in self.base.shapes.iter_mut().enumerate() {
            let Some(e) = shape::lookup(world, &item.shape.id) else {
                continue;
            };
            let shape = world.get::<CanvasShape>(e).unwrap();
            let tf = world.get::<Transform>(e).unwrap();
            if item.position != tf.translation || item.shape.size != shape.size {
                changes.geometry.push(Geometry {
                    index: i,
                    position: item.position,
                    size: item.shape.size,
                });
                item.position = tf.translation;
                item.shape.size = shape.size;
            }
        }
        if !changes.geometry.is_empty() {
            self.push(changes);
        }
    }

    fn push(&mut self, changes: Changes) {
        self.actions.truncate(self.cursor);
        self.actions.push_back(changes);
        if self.actions.len() > LIMIT {
            self.actions.pop_front();
        }
        self.cursor = self.actions.len();
    }

    pub(super) fn travel(&mut self, world: &mut World, redo: bool) {
        if self.is_previewing() || world.resource::<DragState>().0.is_some() {
            return;
        }
        let index = match redo {
            true if self.can_redo() => self.cursor,
            false if self.cursor > 0 => self.cursor - 1,
            _ => return,
        };
        self.prepare_edit(world);
        let action = &mut self.actions[index];
        action.exchange(&mut self.base);
        self.cursor = index + usize::from(redo);
        if let Some(graph_action) = &action.graph_action {
            graph_action.restore(world, &self.base);
        } else if action.rebuilds_graph() {
            self.base.restore(world);
        } else if !action.geometry.is_empty() {
            for g in &action.geometry {
                let item = &self.base.shapes[g.index];
                let Some(entity) = shape::lookup(world, &item.shape.id) else {
                    continue;
                };
                world.get_mut::<Transform>(entity).unwrap().translation = item.position;
                if world.get::<CanvasShape>(entity).unwrap().size != item.shape.size {
                    shape::refresh_shape(world, entity, item.shape.clone());
                }
            }
        }
        if action.rebuilds_graph() {
            return;
        }
        if action.boards.is_some() {
            world.insert_resource(self.base.boards.clone());
        }
        if action.layout.is_some() {
            set_component(world, self.base.layout);
        }
        if action.vars.is_some() {
            set_component(world, self.base.vars.clone());
        }
        if let Some((index, _)) = action.page {
            let code = &self.base.boards.page_mut(index).code;
            world
                .resource_mut::<boards::Boards>()
                .page_mut(index)
                .code
                .clone_from(code);
        }
        if action.source.is_some() && action.graph_action.is_none() {
            write_source(world, self.base.source.clone());
        }
    }
}

struct Geometry {
    index: usize,
    position: Vec3,
    size: Vec2,
}

#[derive(Default)]
struct Changes {
    graph_action: Option<Box<shapes::GraphAction>>,
    geometry: Vec<Geometry>,
    shapes: Vec<Edit<ShapeData>>,
    arrows: Vec<Edit<ArrowData>>,
    source: Option<TextEdit>,
    layout: Option<Option<LayoutSettings>>,
    vars: Option<Option<CanvasVars>>,
    page: Option<(usize, TextEdit)>,
    boards: Option<Box<boards::BoardChanges>>,
}

impl Changes {
    fn rebuilds_graph(&self) -> bool {
        !self.shapes.is_empty()
            || !self.arrows.is_empty()
            || self.boards.as_ref().is_some_and(|b| b.reload)
    }

    fn between(from: &CanvasDocument, to: &CanvasDocument) -> Self {
        Self {
            graph_action: None,
            geometry: Vec::new(),
            shapes: edits(&from.shapes, &to.shapes),
            arrows: edits(&from.arrows, &to.arrows),
            source: TextEdit::between(&from.source, &to.source),
            layout: (from.layout != to.layout).then_some(to.layout),
            vars: (from.vars != to.vars).then(|| to.vars.clone()),
            page: None,
            boards: boards::BoardChanges::between(&from.boards, &to.boards),
        }
    }

    fn exchange(&mut self, doc: &mut CanvasDocument) {
        use std::mem::swap;
        if let Some(action) = &mut self.graph_action {
            action.exchange(doc);
        }
        for g in &mut self.geometry {
            let item = &mut doc.shapes[g.index];
            swap(&mut g.position, &mut item.position);
            swap(&mut g.size, &mut item.shape.size);
        }
        for edit in &mut self.shapes {
            edit.exchange(&mut doc.shapes);
        }
        for edit in &mut self.arrows {
            edit.exchange(&mut doc.arrows);
        }
        if let Some(edit) = &mut self.source {
            edit.exchange(&mut doc.source);
        }
        if let Some(layout) = &mut self.layout {
            swap(layout, &mut doc.layout);
        }
        if let Some(vars) = &mut self.vars {
            swap(vars, &mut doc.vars);
        }
        if let Some((index, edit)) = &mut self.page {
            edit.exchange(&mut doc.boards.page_mut(*index).code);
        }
        if let Some(boards) = &mut self.boards {
            boards.exchange(&mut doc.boards);
        }
    }
}

// Indices are local to the ordered document, never ECS handles. Equal arrows
// occupy distinct slots, so removing one preserves all other occurrences.
pub(super) struct Edit<T> {
    range: std::ops::Range<usize>,
    values: Vec<T>,
}

impl<T> Edit<T> {
    pub(super) fn exchange(&mut self, items: &mut Vec<T>) {
        if self.range.len() == self.values.len() {
            items[self.range.clone()].swap_with_slice(&mut self.values);
            return;
        }
        let end = self.range.start + self.values.len();
        self.values = items
            .splice(self.range.clone(), self.values.drain(..))
            .collect();
        self.range.end = end;
    }
}

pub(super) fn edits<T: PartialEq + Clone>(from: &[T], to: &[T]) -> Vec<Edit<T>> {
    let prefix = from.iter().zip(to).take_while(|(a, b)| a == b).count();
    let suffix = from[prefix..]
        .iter()
        .rev()
        .zip(to[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let end = from.len() - suffix;
    let to = &to[..to.len() - suffix];
    // Equal-length replacements don't shift later indices. The only edit
    // that can change length is always last, in both directions.
    let mut changes = Vec::new();
    let overlap = end.min(to.len());
    let mut values = to.iter().skip(prefix);
    for (i, value) in (prefix..overlap).zip(&mut values) {
        if &from[i] != value {
            changes.push(Edit {
                range: i..i + 1,
                values: vec![value.clone()],
            });
        }
    }
    if overlap < end || values.len() > 0 {
        changes.push(Edit {
            range: overlap..end,
            values: values.cloned().collect(),
        });
    }
    changes
}

pub(super) struct TextEdit {
    range: std::ops::Range<usize>,
    text: String,
}

impl TextEdit {
    pub(super) fn exchange(&mut self, source: &mut String) {
        let previous = source[self.range.clone()].to_owned();
        source.replace_range(self.range.clone(), &self.text);
        self.range.end = self.range.start + self.text.len();
        self.text = previous;
    }

    pub(super) fn between(from: &str, to: &str) -> Option<Self> {
        if from == to {
            return None;
        }
        let start: usize = from
            .chars()
            .zip(to.chars())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c.len_utf8())
            .sum();
        let suffix: usize = from[start..]
            .chars()
            .rev()
            .zip(to[start..].chars().rev())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c.len_utf8())
            .sum();
        Some(Self {
            range: start..from.len() - suffix,
            text: to[start..to.len() - suffix].into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_edit_keeps_only_changed_records_and_utf8_span() {
        let mut before = CanvasDocument::default();
        before.source = "前文 🦀 後文".into();
        before.shapes = (0..128)
            .map(|n| ShapeData {
                shape: CanvasShape::new(n.to_string(), "A".into(), default()),
                position: Vec3::ZERO,
            })
            .collect();
        let mut after = before.clone();
        after.shapes[64].shape.label = "B".into();
        after.source = "前文 🦊 後文".into();
        let mut change = Changes::between(&after, &before);
        assert_eq!(change.shapes.len(), 1);
        assert_eq!(change.shapes[0].values.len(), 1);
        assert_eq!(change.source.as_ref().unwrap().text, "🦀");
        let mut doc = after.clone();
        change.exchange(&mut doc);
        assert_eq!(doc, before);
        change.exchange(&mut doc);
        assert_eq!(doc, after);
    }

    #[test]
    fn list_changes_preserve_order_duplicates_and_equal_suffixes() {
        let cases = [
            vec![],
            vec![1],
            vec![1, 1],
            vec![1, 2, 3, 4],
            vec![1, 4, 3, 4],
            vec![1, 3, 4],
        ];
        for from in &cases {
            for to in &cases {
                let mut data = from.clone();
                let mut changes = edits(from, to);
                for expected in [to, from, to, from] {
                    for edit in &mut changes {
                        edit.exchange(&mut data);
                    }
                    assert_eq!(&data, expected);
                }
            }
        }
    }
}
