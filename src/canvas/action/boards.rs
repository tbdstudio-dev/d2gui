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
    code: String,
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
    fn current(&mut self) -> &mut Page {
        if self.active == 0 {
            &mut self.base
        } else {
            &mut self.pages[self.active - 1]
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
    let before = CanvasDocument::capture(world);
    let mut b = before.boards.clone();
    if b.kind.is_none() {
        b.base.code = before.source.clone();
    }
    let navigate = matches!(edit, Edit::Select(_));
    if !b.change(edit) {
        return;
    }
    if b.kind.is_some() {
        b.board_positions.extend(
            before
                .shapes
                .iter()
                .map(|s| (s.shape.id.clone(), s.position)),
        );
    }
    let reload =
        b.active != before.boards.active || (b.active != 0 && b.kind != before.boards.kind);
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
        CanvasAction::Import(graph).edit(world);
        world.flush();
        let mut locked = Vec::new();
        for (entity, shape, mut t) in world
            .query::<(Entity, &CanvasShape, &mut Transform)>()
            .iter_mut(world)
        {
            if b.locked(&shape.id) {
                locked.push(entity);
            }
            if let Some(pos) = b.board_positions.get(&shape.id) {
                t.translation = *pos;
            }
        }
        for entity in locked {
            world.entity_mut(entity).insert(InheritedBoard);
        }
        container::fit(world);
    }
    if !navigate {
        h.push(Entry::Document(Box::new(before)));
    }
    write_source(world, b.source());
    if b.kind.is_none() {
        b = default();
    }
    world.insert_resource(b);
}
