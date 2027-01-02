use super::*;
use std::collections::HashMap;

/// Canvas-only lock. Inherited shapes remain valid connection endpoints.
#[derive(Component)]
pub(crate) struct InheritedBoard;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Layers,
    Scenarios,
    Steps,
}
impl Kind {
    pub const ALL: [Self; 3] = [Self::Layers, Self::Scenarios, Self::Steps];

    pub fn label(self) -> &'static str {
        match self {
            Self::Layers => "Layers",
            Self::Scenarios => "Scenarios",
            Self::Steps => "Steps",
        }
    }

    pub fn keyword(self) -> &'static str {
        match self {
            Self::Layers => "layers",
            Self::Scenarios => "scenarios",
            Self::Steps => "steps",
        }
    }

    pub fn from_keyword(keyword: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.keyword() == keyword)
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub name: String,
    pub(super) code: String,
}
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Boards {
    pub kind: Option<Kind>,
    pub active: usize,
    pub pages: Vec<Page>,
    base: Page,
    inherited: Vec<String>,
    origins: HashMap<String, usize>,
    // All board pages share the same canvas coordinates.
    pub(in crate::canvas) board_positions: HashMap<String, Vec3>,
}
#[derive(Clone)]
pub enum Edit {
    Add(Kind, String),
    Select(usize),
    Convert(Kind),
    Clear,
    Remove,
    Rename(String),
    Duplicate(String),
    Reorder(usize),
}

impl Boards {
    pub(in crate::canvas) fn page_sources(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.base.code.as_str()).chain(self.pages.iter().map(|p| p.code.as_str()))
    }

    pub fn locked(&self, id: &str) -> bool {
        self.kind.is_some() && self.origins.contains_key(id)
    }

    pub fn shape_board(&self, id: &str) -> usize {
        self.origins.get(id).copied().unwrap_or(self.active)
    }

    pub fn color(index: usize) -> Color {
        if index == 0 {
            return Color::srgb(0.28, 0.56, 0.90);
        }
        // Space adjacent board hues apart even for long sequences.
        Color::hsl((164. + (index - 1) as f32 * 137.508) % 360., 0.62, 0.42)
    }

    pub fn name(&self, index: usize) -> &str {
        if index == 0 {
            "Base"
        } else {
            &self.pages[index - 1].name
        }
    }
    pub fn valid(&self, name: &str) -> bool {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || " _-".contains(c))
            && !name.eq_ignore_ascii_case("base")
            && !self.pages.iter().any(|p| p.name.eq_ignore_ascii_case(name))
    }
    pub(super) fn current(&mut self) -> &mut Page {
        self.page_mut(self.active)
    }
    pub(super) fn page_mut(&mut self, index: usize) -> &mut Page {
        if index == 0 {
            &mut self.base
        } else {
            &mut self.pages[index - 1]
        }
    }
    pub fn conflicts_with_descendant(&self, id: &str) -> bool {
        let pages = match self.kind {
            Some(Kind::Steps) => &self.pages[self.active..],
            Some(Kind::Scenarios) if self.active == 0 => &self.pages[..],
            _ => return false,
        };
        !pages.is_empty() && import::has_shape_id(pages.iter().map(|p| p.code.as_str()), id)
    }

    fn parents(&self) -> Vec<&Page> {
        match (self.kind, self.active) {
            (_, 0) | (Some(Kind::Layers), _) | (None, _) => vec![],
            (Some(Kind::Scenarios), _) => vec![&self.base],
            (Some(Kind::Steps), i) => std::iter::once(&self.base)
                .chain(&self.pages[..i - 1])
                .collect(),
        }
    }
    pub fn preview(&self) -> String {
        let mut pages = self.parents();
        pages.push(if self.active == 0 {
            &self.base
        } else {
            &self.pages[self.active - 1]
        });
        pages
            .iter()
            .map(|p| p.code.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn source(&self) -> String {
        let mut code = self.base.code.clone();
        if let Some(kind) = self.kind {
            code.push_str(&format!("\n{}: {{\n", kind.keyword()));
            for page in &self.pages {
                code.push_str(&format!("  \"{}\": {{\n", page.name));
                for line in page.code.lines() {
                    code.push_str(&format!("    {line}\n"));
                }
                code.push_str("  }\n");
            }
            code.push('}');
        }
        code
    }
    fn change(&mut self, edit: Edit) -> bool {
        let i = self.active;
        match edit {
            Edit::Select(n) if n <= self.pages.len() && n != i => self.active = n,
            Edit::Convert(k) if self.kind.is_some() && self.kind != Some(k) => self.kind = Some(k),
            Edit::Clear if self.kind.is_some() => {
                self.pages.clear();
                self.active = 0;
                self.kind = None;
            }
            Edit::Remove if i > 0 => {
                self.pages.remove(i - 1);
                self.active -= 1;
                if self.pages.is_empty() {
                    self.kind = None;
                }
            }
            Edit::Add(k, name) if self.valid(&name) && self.kind.is_none_or(|old| old == k) => {
                self.kind = Some(k);
                self.pages.insert(i, Page { name, ..default() });
                self.active += 1;
            }
            Edit::Rename(name) if i > 0 && self.valid(&name) => self.current().name = name,
            Edit::Duplicate(name) if i > 0 && self.valid(&name) => {
                let mut page = self.current().clone();
                page.name = name;
                self.pages.insert(i, page);
                self.active += 1;
            }
            Edit::Reorder(n) if i > 0 && n > 0 && n <= self.pages.len() && i != n => {
                let page = self.pages.remove(i - 1);
                self.pages.insert(n - 1, page);
                self.active = n;
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn parse(source: &str) -> Option<Self> {
        let mut b = Self::default();
        let mut base = Vec::new();
        let mut original_base = None;
        for line in import::statements(source) {
            let Some(kind) = line
                .split_once(':')
                .and_then(|(k, _)| Kind::from_keyword(k.trim()))
            else {
                base.push(line);
                continue;
            };
            // Preserve the exact Base text when loading our own trailing board block.
            if let Some((prefix, _)) = source
                .trim_end()
                .strip_suffix(&line)
                .and_then(|s| s.rsplit_once('\n'))
            {
                original_base = Some(prefix.to_owned());
            }
            if b.kind.replace(kind).is_some() {
                return None;
            }
            for entry in import::statements(import::block(&line).1) {
                let (key, rhs) = entry.split_once(':')?;
                let name = key.trim().trim_matches('"').to_owned();
                if !b.valid(&name) || !rhs.trim().starts_with('{') || !rhs.ends_with('}') {
                    return None;
                }
                let code = import::block(rhs)
                    .1
                    .lines()
                    .map(|l| l.strip_prefix("    ").unwrap_or(l))
                    .collect::<Vec<_>>()
                    .join("\n");
                b.pages.push(Page {
                    name,
                    code: code.trim().into(),
                });
            }
        }
        if b.pages.is_empty() {
            return None;
        }
        b.base.code = original_base.unwrap_or_else(|| base.join("\n"));
        if b.kind != Some(Kind::Layers) {
            b.board_positions = import::board_positions(b.page_sources()).unwrap_or_default();
        }
        Some(b)
    }
    pub(super) fn set_render_config(&mut self, config: Vec<D2Var>) {
        let old = import::source_vars(&self.base.code).unwrap_or_default();
        if old.d2_config == config {
            return;
        }
        let mut next = old.clone();
        next.d2_config = config;
        self.base.code = variable_source(&self.base.code, &old, &next).unwrap_or_else(|_| {
            // Imported shorthand vars may not match the editor's formatting.
            let mut lines = import::statements(&self.base.code);
            lines.retain(|line| import::source_vars(line).is_none());
            if !next.is_empty() {
                lines.insert(0, next.to_string());
            }
            lines.join("\n")
        });
    }

    pub(crate) fn base_code(&self) -> &str {
        &self.base.code
    }
}

// Subtract inherited statements once each, including repeated parallel arrows.
pub(super) fn compose(world: &mut World, code: String) -> String {
    let Some(mut b) = world.get_resource_mut::<Boards>() else {
        return code;
    };
    if b.kind.is_none() {
        return code;
    }
    let mut local = import::statements(&code);
    for stmt in &b.inherited {
        if let Some(i) = local.iter().position(|s| s == stmt) {
            local.remove(i);
        }
    }
    b.current().code = local.join("\n");
    b.source()
}

pub(super) fn apply(world: &mut World, h: &mut History, edit: Edit) {
    if world.resource::<DragState>().0.is_some() {
        return;
    }
    let mut b = world.get_resource::<Boards>().cloned().unwrap_or_default();
    let (previous, kind) = (b.active, b.kind);
    if b.kind.is_none() {
        b.base
            .code
            .clone_from(&world.resource::<D2SourceState>().code);
    }
    let navigate = matches!(edit, Edit::Select(_));
    if !b.change(edit) {
        return;
    }
    h.prepare_edit(world);
    let reload = b.active != previous || (b.active != 0 && b.kind != kind);
    if b.kind.is_some() && reload {
        for (s, t) in world.query::<(&CanvasShape, &Transform)>().iter(world) {
            b.board_positions.insert(s.id.clone(), t.translation);
        }
    }
    let source = b.source();
    if reload {
        let inherited_arrows;
        (b.inherited, b.origins, inherited_arrows) =
            import::parse_parents(b.parents().into_iter().map(|p| p.code.as_str()))
                .unwrap_or_default();
        let Some(mut graph) = import::parse_page(&b.preview()) else {
            world.insert_resource(grid::GridWarning("Unable to open this board".into(), 4.));
            return;
        };
        // Parent pages are parsed first. Keep repeated local connections editable
        // even if their endpoints and style match an earlier arrow exactly.
        for arrow in graph.arrows.iter_mut().take(inherited_arrows) {
            arrow.inherited = true;
        }
        // Keep the root renderer settings active on child pages.
        if b.active != 0 {
            graph.vars.d2_config = import::source_vars(b.base_code())
                .unwrap_or_default()
                .d2_config;
        }
        if let Some(error) = graph.grid_error() {
            world.insert_resource(grid::GridWarning(error, 4.));
            return;
        }
        if b.kind.is_none() {
            b = default();
        }
        // The parser already owns the new page. Reuse it as the history base
        // instead of recapturing the entire ECS before and after navigation.
        let mut page = graph.board_document(b, source);
        page.restore(world);
        container::fit(world);
        for item in &mut page.shapes {
            let entity = shape::lookup(world, &item.shape.id).unwrap();
            item.position = world.get::<Transform>(entity).unwrap().translation;
            item.shape.size = world.get::<CanvasShape>(entity).unwrap().size;
        }
        if navigate {
            h.navigate(page);
        } else {
            h.record_after(page);
        }
    } else {
        if b.kind.is_none() {
            b = default();
        }
        write_source(world, source.clone());
        world.insert_resource(b.clone());
        h.board_metadata(b, source);
    }
}

// Renames and reordering don't need a copy of any page's D2 text.
enum PageChanges {
    Rename { index: usize, name: String },
    Reorder { from: usize, to: usize },
    Entries(Vec<history::Edit<Page>>),
}

impl PageChanges {
    fn between(from: &Boards, to: &Boards) -> Self {
        if from.pages.len() == to.pages.len() && from.active > 0 && to.active > 0 {
            let (a, b) = (from.active - 1, to.active - 1);
            if a == b
                && from.pages[a].name != to.pages[b].name
                && from.pages[a].code == to.pages[b].code
                && from.pages[..a] == to.pages[..b]
                && from.pages[a + 1..] == to.pages[b + 1..]
            {
                return Self::Rename {
                    index: a,
                    name: to.pages[b].name.clone(),
                };
            }
            if a != b
                && from.pages[a] == to.pages[b]
                && from.pages[..a]
                    .iter()
                    .chain(&from.pages[a + 1..])
                    .eq(to.pages[..b].iter().chain(&to.pages[b + 1..]))
            {
                return Self::Reorder { from: a, to: b };
            }
        }
        Self::Entries(history::edits(&from.pages, &to.pages))
    }

    fn exchange(&mut self, pages: &mut Vec<Page>) {
        match self {
            Self::Rename { index, name } => std::mem::swap(&mut pages[*index].name, name),
            Self::Reorder { from, to } => {
                let page = pages.remove(*from);
                pages.insert(*to, page);
                std::mem::swap(from, to);
            }
            Self::Entries(edits) => {
                for edit in edits {
                    edit.exchange(pages);
                }
            }
        }
    }
}

// Keep inactive pages out of the history of edits on the current board.
pub(super) struct BoardChanges {
    pub(super) reload: bool,
    kind: Option<Kind>,
    active: usize,
    base_code: Option<history::TextEdit>,
    pages: PageChanges,
    inherited: Vec<history::Edit<String>>,
    origins: Vec<(String, Option<usize>)>,
    positions: Vec<(String, Option<Vec3>)>,
}

fn map_changes<T: Copy + PartialEq>(
    from: &HashMap<String, T>,
    to: &HashMap<String, T>,
) -> Vec<(String, Option<T>)> {
    let mut changes: Vec<_> = from
        .keys()
        .filter(|k| !to.contains_key(*k))
        .map(|k| (k.clone(), None))
        .collect();
    changes.extend(
        to.iter()
            .filter(|(k, v)| from.get(*k) != Some(*v))
            .map(|(k, v)| (k.clone(), Some(*v))),
    );
    changes
}

fn exchange_map<T>(changes: &mut [(String, Option<T>)], map: &mut HashMap<String, T>) {
    for (key, value) in changes {
        *value = match value.take() {
            Some(v) => map.insert(key.clone(), v),
            None => map.remove(key),
        };
    }
}

impl BoardChanges {
    pub(super) fn between(from: &Boards, to: &Boards) -> Option<Box<Self>> {
        if from == to {
            return None;
        }
        Some(Box::new(Self {
            reload: from.active != to.active || from.origins != to.origins,
            kind: to.kind,
            active: to.active,
            base_code: history::TextEdit::between(&from.base.code, &to.base.code),
            pages: PageChanges::between(from, to),
            inherited: history::edits(&from.inherited, &to.inherited),
            origins: map_changes(&from.origins, &to.origins),
            positions: map_changes(&from.board_positions, &to.board_positions),
        }))
    }

    pub(super) fn exchange(&mut self, boards: &mut Boards) {
        std::mem::swap(&mut self.kind, &mut boards.kind);
        std::mem::swap(&mut self.active, &mut boards.active);
        if let Some(edit) = &mut self.base_code {
            edit.exchange(&mut boards.base.code);
        }
        self.pages.exchange(&mut boards.pages);
        for edit in &mut self.inherited {
            edit.exchange(&mut boards.inherited);
        }
        exchange_map(&mut self.origins, &mut boards.origins);
        exchange_map(&mut self.positions, &mut boards.board_positions);
    }
}
