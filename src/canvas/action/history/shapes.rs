use super::*;
use std::collections::HashMap;

// Stable IDs identify ECS objects. Slots only preserve the order of the
// materialized document for adjoining imports and other ordered edits.
#[derive(Default)]
pub(super) struct GraphAction {
    operation: Operation,
    arrows: Vec<Edit<ArrowData>>,
    // Includes promoted children, resized ancestors and shifted siblings.
    affected: Vec<ShapeData>,
    page: Option<TextEdit>,
}

#[derive(Default)]
enum Operation {
    #[default]
    Update,
    Add {
        index: usize,
        id: String,
        connections: Vec<usize>,
    },
    Delete {
        index: usize,
        shape: Box<ShapeData>,
        connections: Vec<(usize, ArrowData)>,
    },
}

impl Operation {
    fn delete(doc: &mut CanvasDocument, index: usize) -> Self {
        let shape = Box::new(doc.shapes.remove(index));
        let mut connections = Vec::new();
        for i in (0..doc.arrows.len()).rev() {
            if doc.arrows[i].shape_ids.contains(&shape.shape.id) {
                connections.push((i, doc.arrows.remove(i)));
            }
        }
        connections.reverse();
        Self::Delete {
            index,
            shape,
            connections,
        }
    }

    fn exchange(&mut self, doc: &mut CanvasDocument) {
        *self = match std::mem::take(self) {
            Self::Update => Self::Update,
            Self::Add { index, .. } => Self::delete(doc, index),
            Self::Delete {
                index,
                shape,
                connections,
            } => {
                let id = shape.shape.id.clone();
                doc.shapes.insert(index, *shape);
                let connections = connections
                    .into_iter()
                    .map(|(i, a)| {
                        doc.arrows.insert(i, a);
                        i
                    })
                    .collect();
                Self::Add {
                    index,
                    id,
                    connections,
                }
            }
        };
    }
}

impl History {
    pub(in crate::canvas::action) fn prepare_edit(&mut self, world: &mut World) {
        if self.is_previewing() {
            return;
        }
        if !self.initialized {
            self.base = CanvasDocument::capture(world);
            self.initialized = true;
            return;
        }
        // The source editor also parses the vars block into a component.
        let vars = world.query::<&CanvasVars>().iter(world).next();
        if vars != self.base.vars.as_ref() {
            for i in self.cursor.saturating_sub(1)..(self.cursor + 1).min(self.actions.len()) {
                self.actions[i]
                    .vars
                    .get_or_insert_with(|| self.base.vars.clone());
            }
            self.base.vars = vars.cloned();
        }
        let code = &world.resource::<D2SourceState>().code;
        if code != &self.base.source {
            for i in self.cursor.saturating_sub(1)..(self.cursor + 1).min(self.actions.len()) {
                let mut target = self.base.source.clone();
                if let Some(edit) = &mut self.actions[i].source {
                    edit.exchange(&mut target);
                }
                self.actions[i].source = TextEdit::between(code, &target);
            }
            self.base.source.clone_from(code);
        }
    }

    pub(in crate::canvas::action) fn begin_shape_preview(&mut self) {
        self.shape_preview = true;
    }

    pub(in crate::canvas::action) fn finish_preview(&mut self, world: &mut World, save: bool) {
        if !self.is_previewing() {
            return;
        }
        if save {
            self.commit_graph(world, ShapeEdit::Update);
        } else {
            for (entity, old) in self.pending_arrows.drain() {
                if let Some(arrow) = old {
                    world.entity_mut(entity).insert(arrow);
                }
            }
            let mut patch = GraphAction::default();
            patch.collect_updates(world, &self.base, &self.affected);
            patch.restore(world, &self.base);
            self.shape_preview = false;
            self.affected.clear();
        }
    }

    pub(in crate::canvas::action) fn commit_graph(&mut self, world: &mut World, edit: ShapeEdit) {
        self.shape_preview = false;
        let doc = &mut self.base;
        let mut patch = GraphAction::default();
        patch.collect_updates(world, doc, &self.affected);
        self.affected.clear();
        patch.operation = match edit {
            ShapeEdit::Update => Operation::Update,
            ShapeEdit::Delete(id) => {
                let index = doc
                    .shapes
                    .iter()
                    .position(|s| s.shape.id == id)
                    .expect("deleted shape in base");
                Operation::delete(doc, index)
            }
            ShapeEdit::Add(id) => {
                let entity = shape::lookup(world, &id).expect("new shape has been flushed");
                let shape = world.get::<CanvasShape>(entity).unwrap();
                let tf = world.get::<Transform>(entity).unwrap();
                doc.shapes.push(ShapeData {
                    shape: shape.clone(),
                    position: tf.translation,
                });
                Operation::Add {
                    index: doc.shapes.len() - 1,
                    id,
                    connections: Vec::new(),
                }
            }
        };
        patch.arrows = arrows::commit(world, &mut self.pending_arrows, &mut doc.arrows);
        patch.swap_updates(doc);
        if doc.boards.kind.is_some() {
            let page = &mut doc.boards.current().code;
            let mut boards = world.resource_mut::<boards::Boards>();
            let current = &boards.current().code;
            patch.page = TextEdit::between(current, page);
            page.clone_from(current);
        }
        let code = &world.resource::<D2SourceState>().code;
        let source = TextEdit::between(code, &doc.source);
        if matches!(patch.operation, Operation::Update)
            && patch.arrows.is_empty()
            && patch.affected.is_empty()
            && patch.page.is_none()
            && source.is_none()
        {
            return;
        }
        doc.source.clone_from(code);
        self.push(Changes {
            graph_action: Some(Box::new(patch)),
            source,
            ..default()
        });
    }
}

impl GraphAction {
    // Borrow the live components. Only changed shapes need owned history data.
    fn collect_updates(
        &mut self,
        world: &mut World,
        doc: &CanvasDocument,
        ids: &std::collections::HashSet<String>,
    ) {
        if ids.is_empty() {
            return;
        }
        for old in doc.shapes.iter().filter(|s| ids.contains(&s.shape.id)) {
            let Some(entity) = shape::lookup(world, &old.shape.id) else {
                continue;
            };
            let shape = world.get::<CanvasShape>(entity).unwrap();
            let tf = world.get::<Transform>(entity).unwrap();
            if shape != &old.shape || tf.translation != old.position {
                self.affected.push(ShapeData {
                    shape: shape.clone(),
                    position: tf.translation,
                });
            }
        }
    }

    fn swap_updates(&mut self, doc: &mut CanvasDocument) {
        if self.affected.is_empty() {
            return;
        }
        let mut updates: HashMap<_, _> = self
            .affected
            .iter_mut()
            .map(|s| (s.shape.id.clone(), s))
            .collect();
        for item in &mut doc.shapes {
            if let Some(old) = updates.remove(&item.shape.id) {
                std::mem::swap(old, item);
            }
        }
    }

    fn exchange_arrows(&mut self, doc: &mut CanvasDocument) {
        self.arrows.reverse();
        for edit in &mut self.arrows {
            edit.exchange(&mut doc.arrows);
        }
    }

    pub(super) fn exchange(&mut self, doc: &mut CanvasDocument) {
        self.swap_updates(doc);
        // Undo the arrow edits before restoring a removed container. Redo
        // removes it first so the slots refer to the same ordered list.
        if matches!(self.operation, Operation::Add { .. }) {
            self.operation.exchange(doc);
            self.exchange_arrows(doc);
        } else {
            self.exchange_arrows(doc);
            self.operation.exchange(doc);
        }
        if let Some(page) = &mut self.page {
            page.exchange(&mut doc.boards.current().code);
        }
    }

    pub(super) fn restore(&self, world: &mut World, doc: &CanvasDocument) {
        let changed: std::collections::HashSet<_> =
            self.affected.iter().map(|s| &s.shape.id).collect();
        match &self.operation {
            Operation::Update => {}
            Operation::Delete { shape, .. } => {
                let entity = shape::lookup(world, &shape.shape.id).expect("shape being removed");
                remove_connections(world, entity);
                world.despawn(entity);
            }
            Operation::Add {
                index,
                id,
                connections,
            } => {
                let item = &doc.shapes[*index];
                let mut ids: HashMap<_, _> = connections
                    .iter()
                    .flat_map(|i| &doc.arrows[*i].shape_ids)
                    .filter_map(|key| shape::lookup(world, key).map(|e| (key.clone(), e)))
                    .collect();
                world.resource_scope(|world, assets: Mut<ArrowHeadAssets>| {
                    let mut commands = world.commands();
                    let e = spawn_draggable_shape(
                        &mut commands,
                        item.position.truncate(),
                        item.shape.clone(),
                    );
                    commands
                        .entity(e)
                        .insert(Transform::from_translation(item.position));
                    ids.insert(id.clone(), e);
                    for index in connections {
                        document_io::spawn_arrow(
                            &mut commands,
                            &assets,
                            &ids,
                            doc.arrows[*index].clone(),
                        );
                    }
                });
                world.flush();
            }
        }
        for item in doc
            .shapes
            .iter()
            .filter(|s| changed.contains(&s.shape.id))
            .take(changed.len())
        {
            let e = shape::lookup(world, &item.shape.id).expect("affected shape");
            world.get_mut::<Transform>(e).unwrap().translation = item.position;
            shape::refresh_shape(world, e, item.shape.clone());
        }
        for edit in &self.arrows {
            arrows::restore(world, edit, &doc.arrows);
        }
        if doc.boards.kind.is_some() {
            let mut boards = world.resource_mut::<boards::Boards>();
            if let Some(code) = doc.boards.page_sources().nth(doc.boards.active) {
                boards.current().code = code.to_owned();
            }
        }
        write_source(world, doc.source.clone());
    }
}
