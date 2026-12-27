use super::{
    ArrowNode, CanvasShape, CanvasVars,
    arrow::{ArrowDirection, ArrowHeadAssets, ArrowStyle, CanvasArrow, spawn_styled_arrow},
    document::ArrowData,
    shape::{
        ClassMember, Dimensions, LabelFont, ShapeKind, SqlColumn, TextFormat, TextShape, TextStyle,
    },
    spawn_draggable_shape,
};
use bevy::prelude::*;

#[derive(Default)]
pub(crate) struct ParsedGraph {
    pub(super) boards: Option<super::action::boards::Boards>,
    settings: super::LayoutSettings,
    pub(super) vars: CanvasVars,
    shapes: Vec<CanvasShape>,
    pub(super) arrows: Vec<ArrowData>,
}

impl ParsedGraph {
    pub(crate) fn grid_error(&self) -> Option<String> {
        let rules = super::grid::GridRules::new(self.settings, self.shapes.iter());
        self.arrows
            .iter()
            .flat_map(|arrow| arrow.shape_ids.windows(2))
            .find_map(|p| {
                rules
                    .forbidden(&p[0], &p[1])
                    .then(|| super::grid::conflict(&p[0], &p[1]))
            })
    }
}

// Do not tokenize D2 syntax inside Markdown, source code or formulas.
fn block_string(input: &str) -> Option<(&str, &str, &str)> {
    let rest = input.trim_start_matches('|');
    let fence = &input[..input.len() - rest.len()];
    if fence.is_empty() {
        return None;
    }
    let (language, body) = rest.split_at(rest.find(char::is_whitespace)?);
    if language.is_empty()
        || !language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_+.-#".contains(c))
    {
        return None;
    }
    let (content, tail) = body.split_once(fence)?;
    Some((language, content, tail))
}

fn unindent(body: &str) -> String {
    let body = body.trim_end_matches([' ', '\t']);
    let Some(body) = body.strip_prefix('\n') else {
        return body.trim().to_owned();
    };
    let body = body.strip_suffix('\n').unwrap_or(body);
    let indent = body
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start_matches([' ', '\t']).len())
        .min()
        .unwrap_or(0);
    body.split('\n')
        .map(|l| {
            if l.trim().is_empty() {
                ""
            } else {
                &l[indent..]
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// Split at one nesting level, keeping quoted types and constraint blocks intact.
pub(super) fn statements(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut comment = false;
    let mut chars = text.char_indices().chain([(text.len(), '\n')]).peekable();
    while let Some((index, ch)) = chars.next() {
        if comment {
            if ch != '\n' {
                continue;
            }
            comment = false;
        }
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else {
            if ch == '|'
                && current.trim_end().ends_with(':')
                && let Some((_, _, rest)) = block_string(&text[index..])
            {
                let end = text.len() - rest.len();
                current.push_str(&text[index..end]);
                while chars.peek().is_some_and(|(i, _)| *i < end) {
                    chars.next();
                }
                continue;
            }
            match ch {
                '"' | '\'' => quote = Some(ch),
                '#' if current
                    .rsplit(['\n', ';'])
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .is_empty() =>
                {
                    comment = true;
                    continue;
                }
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                '\n' | ';' if depth == 0 => {
                    if !current.trim().is_empty() {
                        result.push(current.trim().to_owned());
                    }
                    current.clear();
                    continue;
                }
                _ => {}
            }
        }
        current.push(ch);
    }
    result
}

fn value(raw: &str) -> String {
    let raw = raw.trim();
    serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.to_owned())
}

pub(super) fn block(rhs: &str) -> (&str, &str) {
    if let Some(inner) = rhs.trim_end().strip_suffix('}')
        && let Some(open) = inner
            .char_indices()
            .scan((false, false), |(quoted, escaped), (i, c)| {
                if *escaped {
                    *escaped = false;
                } else if c == '\\' {
                    *escaped = true;
                } else if c == '"' {
                    *quoted = !*quoted;
                }
                Some((c == '{' && !*quoted).then_some(i))
            })
            .flatten()
            .next()
    {
        (inner[..open].trim(), &inner[open + 1..])
    } else {
        (rhs.trim(), "")
    }
}

// Preserve raw values (including quoted strings and nested maps) when rebuilding D2.
fn read_vars(vars: &mut CanvasVars, head: &str, rhs: &str) -> bool {
    let entries = if head == "vars" {
        statements(block(rhs).1)
    } else if let Some(key) = head.strip_prefix("vars.") {
        vec![format!("{key}:{rhs}")]
    } else {
        return false;
    };
    for entry in entries {
        let Some((key, raw)) = entry.split_once(':') else {
            continue;
        };
        let key = key.trim();
        if key == "d2-config" {
            for setting in statements(block(raw).1) {
                if let Some((name, value)) = setting.split_once(':') {
                    vars.set_d2_config(name.trim(), value.trim());
                }
            }
        } else if let Some(name) = key.strip_prefix("d2-config.") {
            vars.set_d2_config(name, raw.trim());
        } else {
            vars.set_var(key, raw.trim());
        }
    }
    true
}

#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn animation_interval(code: &str) -> u32 {
    let mut vars = CanvasVars::default();
    let mut sequence = false;
    for line in statements(code) {
        let Some((key, rhs)) = line.split_once(':') else {
            continue;
        };
        if matches!(key.trim(), "steps" | "scenarios") && !block(rhs).1.trim().is_empty() {
            sequence = true;
        }
        read_vars(&mut vars, key.trim(), rhs);
    }
    if !sequence {
        return 0;
    }
    let Some(value) = vars.get_d2_config("animate-interval") else {
        return 1200;
    };
    let value = value.trim_matches('"');
    if let Some(ms) = value.strip_suffix("ms") {
        ms.parse().unwrap_or(0)
    } else if let Some(seconds) = value.strip_suffix('s') {
        seconds
            .parse::<f64>()
            .map(|s| (s * 1000.).round() as u32)
            .unwrap_or(0)
    } else {
        value.parse().unwrap_or(0)
    }
}

#[test]
fn animation_targets_only_sequences_and_honors_explicit_timing() {
    for code in [
        "a -> b",
        "steps: {}",
        "layers: {sample: {a -> b}}",
        "a: \"steps: {x}\"",
        "# steps: {x}
a: A",
    ] {
        assert_eq!(animation_interval(code), 0);
    }
    let steps = "a -> b
steps: {first: {b -> c}}";
    assert_eq!(animation_interval(steps), 1200);
    assert_eq!(animation_interval("scenarios: {error: {a -> b}}"), 1200);
    for (value, expected) in [("0", 0), ("1500", 1500), ("800ms", 800), ("1.5s", 1500)] {
        assert_eq!(
            animation_interval(&format!(
                "vars: {{d2-config: {{animate-interval: {value}}}}}
{steps}"
            )),
            expected
        );
    }
}

pub(crate) fn source_vars(code: &str) -> Option<CanvasVars> {
    let mut vars = CanvasVars::default();
    for line in statements(code) {
        if let Some((head, rhs)) = line.split_once(':') {
            read_vars(&mut vars, head.trim(), rhs);
        }
    }
    (!vars.is_empty()).then_some(vars)
}

fn read_font(font: &mut LabelFont, key: &str, raw: &str) {
    match key {
        "font-size" => font.size = value(raw).parse().ok(),
        "font-color" => font.color = Some(value(raw)),
        _ => {}
    }
}

fn read_text_style(style: &mut TextStyle, key: &str, raw: &str) {
    let val = value(raw);
    match key {
        "font-size" | "font-color" => {}
        "bold" => style.bold = val.parse().ok(),
        "italic" => style.italic = val.parse().ok(),
        "underline" => style.underline = val.parse().ok(),
        _ => {
            style.extra.insert(key.into(), raw.trim().into());
        }
    }
}
fn read_dimension(dims: &mut Dimensions, key: &str, raw: &str) -> Option<()> {
    let field = match key {
        "width" => &mut dims.width,
        "height" => &mut dims.height,
        _ => return Some(()),
    };
    *field = Some(value(raw).parse::<u32>().ok().filter(|&n| n > 0)?);
    Some(())
}

fn parse_shape(
    id: &str,
    rhs: &str,
    mut dims: Dimensions,
    mut font: LabelFont,
) -> Option<CanvasShape> {
    let rhs = rhs.trim();
    let string = block_string(rhs);
    let (label, body) = block(string.map_or(rhs, |(_, _, rest)| rest));

    // Normalize "style: { ... }" and "style.key: value" before reading any shape kind.
    let properties = statements(body);
    let mut entries = Vec::new();
    let mut styles = Vec::new();
    for line in &properties {
        let Some((key, raw)) = line.split_once(':') else {
            continue;
        };
        let (key, raw) = (key.trim(), raw.trim());
        read_dimension(&mut dims, key, raw)?;
        if let Some(name) = key.strip_prefix("style.") {
            styles.push((name.to_owned(), raw.to_owned()));
        } else if key == "style" {
            for entry in statements(block(raw).1) {
                if let Some((name, v)) = entry.split_once(':') {
                    styles.push((name.trim().to_owned(), v.trim().to_owned()));
                }
            }
        } else {
            entries.push((key, raw));
        }
    }
    for (name, raw) in &styles {
        read_font(&mut font, name, raw);
    }
    let kind = entries
        .iter()
        .find(|(k, _)| *k == "shape")
        .map(|(_, v)| value(v))
        .unwrap_or_else(|| "rectangle".into());
    if string.is_some() || kind == "text" {
        let (format, content) = if let Some((language, body, _)) = string {
            (TextFormat::Block(language.into()), unindent(body))
        } else {
            (
                TextFormat::Plain,
                if label.is_empty() {
                    id.into()
                } else {
                    value(label)
                },
            )
        };
        let near = entries
            .iter()
            .find(|(k, _)| *k == "near")
            .map(|(_, v)| value(v));
        let mut style = TextStyle::default();
        for (name, raw) in styles {
            read_text_style(&mut style, &name, &raw);
        }
        let mut shape = CanvasShape::new(
            id.into(),
            content,
            ShapeKind::Text(TextShape {
                format,
                near,
                style,
            }),
        );
        shape.dimensions = dims;
        shape.font = font;
        return Some(shape);
    }
    let mut shape = CanvasShape::new(
        id.into(),
        if label.is_empty() {
            id.into()
        } else {
            value(label)
        },
        ShapeKind::from_d2(&kind),
    );
    if let ShapeKind::Basic(b) = &mut shape.kind {
        b.icon = entries
            .iter()
            .find(|(k, _)| *k == "icon")
            .map(|(_, raw)| value(raw));
        for (key, raw) in styles {
            let v = value(&raw);
            match key.as_str() {
                "fill" => b.style.fill = Some(v),
                "stroke" => b.style.stroke = Some(v),
                "stroke-width" => b.style.stroke_width = v.parse().ok(),
                "stroke-dash" => b.style.stroke_dash = v.parse().ok(),
                "border-radius" => b.style.border_radius = v.parse().ok(),
                "shadow" => b.style.shadow = v == "true",
                "3d" => b.style.three_d = v == "true",
                _ => {}
            }
        }
    } else {
        for (key, rhs) in entries {
            if matches!(key, "shape" | "icon" | "width" | "height") {
                continue;
            }
            let (ty, attrs) = block(rhs);
            match &mut shape.kind {
                ShapeKind::Class(c) => c.members.push(ClassMember::from_d2(value(key), value(ty))),
                ShapeKind::SqlTable(t) => {
                    let constraint = statements(attrs)
                        .iter()
                        .find_map(|line| {
                            let (key, val) = line.split_once(':')?;
                            (key.trim() == "constraint").then(|| value(val))
                        })
                        .filter(|s| !s.is_empty());
                    t.columns.push(SqlColumn {
                        name: value(key),
                        ty: value(ty),
                        constraint,
                    });
                }
                ShapeKind::Basic(_) | ShapeKind::Text(_) => {}
            }
        }
    }
    shape.dimensions = dims;
    shape.font = font;
    Some(shape)
}

// Resolve source paths separately from the stable, globally unique canvas IDs.
#[derive(Default)]
struct Parser {
    graph: ParsedGraph,
    paths: std::collections::HashMap<String, usize>,
}
impl Parser {
    fn ensure(&mut self, path: &str) -> Option<usize> {
        if let Some(&i) = self.paths.get(path) {
            return Some(i);
        }
        let (parent, name) = match path.rsplit_once('.') {
            Some((prefix, name)) => {
                let i = self.ensure(prefix)?;
                let s = &self.graph.shapes[i];
                if !matches!(s.kind, ShapeKind::Basic(_)) {
                    return None;
                }
                (Some(s.id.clone()), name)
            }
            None => (None, path),
        };
        if name.is_empty() {
            return None;
        }
        let mut id = name.to_string();
        let mut suffix = 2;
        while self.graph.shapes.iter().any(|s| s.id == id) {
            id = format!("{name}_{suffix}");
            suffix += 1;
        }
        let mut shape = CanvasShape::new(id, name.into(), default());
        shape.parent_id = parent;
        let i = self.graph.shapes.len();
        self.graph.shapes.push(shape);
        self.paths.insert(path.into(), i);
        Some(i)
    }
    fn scope(&mut self, scope: &str, body: &str) -> Option<()> {
        for line in statements(body) {
            // Colons inside the style block of an unlabelled edge are not labels.
            let (start, _) = block(&line);
            let (head, rhs) = if start.contains(':') {
                line.split_once(':')?
            } else {
                (line.as_str(), "")
            };
            let head = head.trim();
            if scope.is_empty() && read_vars(&mut self.graph.vars, head, rhs) {
                continue;
            }
            if matches!(head, "layout" | "direction") {
                let settings = if scope.is_empty() {
                    &mut self.graph.settings
                } else {
                    let i = *self.paths.get(scope)?;
                    let ShapeKind::Basic(basic) = &mut self.graph.shapes[i].kind else {
                        return None;
                    };
                    &mut basic.layout
                };
                let value = rhs.trim().trim_matches('"');
                if head == "layout" {
                    settings.layout = Some(super::D2Layout::parse(value)?);
                } else {
                    settings.direction = Some(super::D2Direction::parse(value)?);
                }
                continue;
            }
            if matches!(
                head,
                "" | "vars"
                    | "shape"
                    | "icon"
                    | "label"
                    | "style"
                    | "tooltip"
                    | "link"
                    | "width"
                    | "height"
            ) || head.starts_with("style.")
            {
                continue;
            }
            if let Some(sep) = ["<->", "->", "<-", "--"]
                .into_iter()
                .find(|sep| head.contains(sep))
            {
                let mut shape_ids = Vec::new();
                for part in block(head).0.split(sep) {
                    let mut base = scope;
                    let mut key = part.trim();
                    while let Some(rest) = key.strip_prefix("_.") {
                        base = base.rsplit_once('.').map_or("", |(p, _)| p);
                        key = rest;
                    }
                    let path = if base.is_empty() {
                        key.to_owned()
                    } else {
                        format!("{base}.{key}")
                    };
                    let i = self.ensure(&path)?;
                    shape_ids.push(self.graph.shapes[i].id.clone());
                }
                let (label, attrs) = block(rhs);
                let label = value(label);
                let mut style = ArrowStyle::default();
                for attr in statements(if rhs.is_empty() { block(head).1 } else { attrs }) {
                    if let Some((k, v)) = attr.split_once(':') {
                        let v = value(v);
                        match k.trim() {
                            "style.stroke" => style.stroke = Some(v),
                            "style.stroke-width" => style.stroke_width = v.parse().ok(),
                            "style.animated" => style.animated = v == "true",
                            _ => {}
                        }
                    }
                }
                self.graph.arrows.push(ArrowData {
                    inherited_step: false,
                    shape_ids,
                    label: (!label.is_empty()).then_some(label),
                    direction: ArrowDirection::from_d2_str(sep),
                    style,
                });
                continue;
            }
            if !line.contains(':') && scope.is_empty() {
                continue;
            }
            let path = if scope.is_empty() {
                head.to_owned()
            } else {
                format!("{scope}.{head}")
            };
            if let Some((owner, key @ ("font-size" | "font-color"))) = path.rsplit_once(".style.") {
                let i = self.ensure(owner)?;
                read_font(&mut self.graph.shapes[i].font, key, rhs);
                continue;
            }
            if let Some((owner, key @ ("width" | "height"))) = path.rsplit_once('.') {
                let i = self.ensure(owner)?;
                read_dimension(&mut self.graph.shapes[i].dimensions, key, rhs)?;
                continue;
            }
            let i = self.ensure(&path)?;
            let current = &self.graph.shapes[i];
            let mut shape = parse_shape(
                head.rsplit('.').next()?,
                rhs,
                current.dimensions,
                current.font.clone(),
            )?;
            shape.id = current.id.clone();
            shape.parent_id = current.parent_id.clone();
            let nested = matches!(shape.kind, ShapeKind::Basic(_));
            if !nested
                && self
                    .graph
                    .shapes
                    .iter()
                    .any(|s| s.parent_id.as_ref() == Some(&shape.id))
            {
                return None;
            }
            self.graph.shapes[i] = shape;
            if nested {
                self.scope(&path, block(rhs).1)?;
            }
        }
        Some(())
    }
}
pub(crate) fn parse(d2_code: &str) -> Option<ParsedGraph> {
    if let Some(boards) = super::action::boards::Boards::parse(d2_code) {
        let mut graph = parse_page(boards.base_code())?;
        graph.boards = Some(boards);
        return Some(graph);
    }
    let graph = parse_page(d2_code)?;
    (!graph.shapes.is_empty()).then_some(graph)
}
// Resolve inherited IDs with the same path and collision rules as the canvas.
pub(super) fn parse_parents<'a>(
    pages: impl Iterator<Item = &'a str>,
) -> Option<(Vec<String>, std::collections::HashMap<String, usize>, usize)> {
    let mut parser = Parser::default();
    let mut origins = std::collections::HashMap::new();
    for (index, source) in pages.enumerate() {
        let start = parser.graph.shapes.len();
        parser.scope("", source)?;
        for shape in &parser.graph.shapes[start..] {
            origins.insert(shape.id.clone(), index);
        }
    }
    // Render settings belong to the document, not the inherited shape delta.
    parser.graph.vars.d2_config.clear();
    Some((
        parser.graph.statements(),
        origins,
        parser.graph.arrows.len(),
    ))
}

pub(super) fn step_positions<'a>(
    pages: impl Iterator<Item = &'a str>,
) -> Option<std::collections::HashMap<String, Vec3>> {
    let mut parser = Parser::default();
    for code in pages {
        parser.scope("", code)?;
    }
    let positions = super::container::initial_positions(&mut parser.graph.shapes);
    Some(
        parser
            .graph
            .shapes
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.clone(), positions[&s.id].extend((i + 1) as f32 * 10.)))
            .collect(),
    )
}

// Future objects are display-only. Parse through the active page first to
// resolve references and distinguish new edges from already visible ones.
pub(super) fn future_items(
    b: &super::action::boards::Boards,
) -> Option<(Vec<(usize, CanvasShape)>, Vec<ArrowData>)> {
    let mut parser = Parser::default();
    let mut future = Vec::new();
    let mut arrows = 0;
    for (index, code) in b.step_sources().enumerate() {
        let start = parser.graph.shapes.len();
        parser.scope("", code)?;
        if index <= b.active {
            arrows = parser.graph.arrows.len();
        } else {
            future.extend((start..parser.graph.shapes.len()).map(|i| (index, i)));
        }
    }
    Some((
        future
            .into_iter()
            .map(|(index, i)| (index, parser.graph.shapes[i].clone()))
            .collect(),
        parser.graph.arrows.split_off(arrows),
    ))
}

pub(super) fn parse_page(code: &str) -> Option<ParsedGraph> {
    let mut parser = Parser::default();
    parser.scope("", code)?;
    Some(parser.graph)
}
impl ParsedGraph {
    pub(super) fn contains_shape(&self, id: &str) -> bool {
        self.shapes.iter().any(|s| s.id == id)
    }
    pub(super) fn contains_arrow(&self, arrow: &CanvasArrow) -> bool {
        self.arrows.contains(&ArrowData::from(arrow))
    }
    pub(super) fn statements(&self) -> Vec<String> {
        let arrows = self
            .arrows
            .iter()
            .map(|a| CanvasArrow {
                nodes: a
                    .shape_ids
                    .iter()
                    .map(|id| ArrowNode {
                        entity: Entity::PLACEHOLDER,
                        shape_id: id.clone(),
                    })
                    .collect(),
                label: a.label.clone(),
                direction: a.direction,
                style: a.style.clone(),
            })
            .collect::<Vec<_>>();
        statements(
            &crate::windows::d2_source_code::graph_to_code::build_d2_source_string(
                self.settings.explicit().iter(),
                (!self.vars.is_empty()).then_some(&self.vars).into_iter(),
                self.shapes.iter(),
                arrows.iter(),
            ),
        )
    }
}

pub(crate) fn spawn_import(
    commands: &mut Commands,
    arrow_assets: &ArrowHeadAssets,
    graph: ParsedGraph,
) {
    let ParsedGraph {
        settings,
        vars,
        mut shapes,
        arrows: parsed_arrows,
        boards,
    } = graph;

    if !vars.is_empty() {
        commands.spawn(vars);
    }
    if let Some(settings) = settings.explicit() {
        commands.spawn(settings);
    }
    let positions = if shapes.iter().any(|s| s.parent_id.is_some()) {
        super::container::initial_positions(&mut shapes)
    } else {
        default()
    };
    let mut left = -(shapes.iter().map(|s| s.size.x).sum::<f32>()
        + 35. * shapes.len().saturating_sub(1) as f32)
        * 0.5;
    let mut id_to_entity = Vec::with_capacity(shapes.len());
    for (idx, shape) in shapes.into_iter().enumerate() {
        let x = left + shape.size.x * 0.5;
        left += shape.size.x + 35.;
        let y = if idx % 2 == 0 { 20. } else { -20. };
        let z = (idx + 1) as f32 * 10.;
        let id = shape.id.clone();
        let pos = positions.get(&id).copied().unwrap_or(Vec2::new(x, y));
        let location = boards
            .as_ref()
            .and_then(|b| b.step_positions.get(&id))
            .copied()
            .unwrap_or(pos.extend(z));
        let ent = spawn_draggable_shape(commands, location.truncate(), shape);
        commands
            .entity(ent)
            .insert(Transform::from_translation(location));
        id_to_entity.push((id, ent));
    }

    if let Some(b) = boards {
        commands.insert_resource(b);
    }
    for ArrowData {
        inherited_step,
        shape_ids: ids,
        label,
        direction,
        style,
    } in parsed_arrows
    {
        let nodes: Vec<ArrowNode> = ids
            .into_iter()
            .filter_map(|id| {
                id_to_entity
                    .iter()
                    .find(|(eid, _)| eid == &id)
                    .map(|(_, ent)| ArrowNode {
                        entity: *ent,
                        shape_id: id,
                    })
            })
            .collect();
        if nodes.len() >= 2 {
            let entity = spawn_styled_arrow(
                commands,
                arrow_assets,
                CanvasArrow {
                    nodes,
                    label,
                    direction,
                    style,
                },
            );
            if inherited_step {
                commands
                    .entity(entity)
                    .insert(super::action::boards::InheritedStep);
            }
        }
    }
}

/// 從 localStorage 讀取儲存的 D2 source code
pub fn get_saved_d2_code() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        (|| {
            let window = web_sys::window()?;
            let storage = window.local_storage().ok()??;
            storage.get("vut_d2_source_code").ok()?
        })()
        .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        "".to_string()
    }
}

pub fn spawn_initial_canvas(mut commands: Commands, arrow_assets: Res<ArrowHeadAssets>) {
    let loaded_code = get_saved_d2_code();
    if let Some(graph) = parse(&loaded_code) {
        spawn_import(&mut commands, &arrow_assets, graph);
    } else if let Some(vars) = source_vars(&loaded_code) {
        commands.spawn(vars);
    }
}

#[cfg(test)]
#[test]
fn mixed_class_members_keep_order_and_basic_shapes_keep_kind() {
    use crate::canvas::shape::{BasicShapeKind, ClassMember, ShapeKind};
    let graph =
        parse("a: {shape: class; f(): int; x: string; g(): bool}\nb: {shape: circle}").unwrap();
    let ShapeKind::Class(c) = &graph.shapes[0].kind else {
        panic!()
    };
    assert!(matches!(
        c.members.as_slice(),
        [
            ClassMember::Method(_),
            ClassMember::Field(_),
            ClassMember::Method(_)
        ]
    ));
    let ShapeKind::Basic(b) = &graph.shapes[1].kind else {
        panic!()
    };
    assert_eq!(b.kind, BasicShapeKind::Circle);
    for shape in graph.shapes {
        assert_eq!(parse(&shape.to_string()).unwrap().shapes, vec![shape]);
    }
}

#[test]
fn dimensions_round_trip_without_becoming_children_or_members() {
    for kind in ["rectangle", "oval", "class", "sql-table", "text"] {
        let source = format!("a: test {{ shape: {kind}; width: 235; height: 110 }}");
        let graph = parse(&source).unwrap();
        assert_eq!(graph.shapes.len(), 1);
        let shape = &graph.shapes[0];
        assert_eq!(shape.dimensions.width, Some(235));
        assert_eq!(shape.dimensions.height, Some(110));
        assert_eq!(
            shape.size,
            CanvasShape::new(default(), default(), shape.kind.clone()).size
        );
        let code = shape.to_string();
        assert_eq!(code.matches("width:").count(), 1);
        assert_eq!(code.matches("height:").count(), 1);
        assert_eq!(parse(&code).unwrap().shapes, graph.shapes);
    }
    let graph = parse("group: { child: { shape: circle } }\ngroup.child.height: 180").unwrap();
    assert_eq!(graph.shapes.len(), 2);
    assert_eq!(graph.shapes[1].dimensions.height, Some(180));
    assert_eq!(graph.shapes[1].size, super::shape::DEFAULT_SHAPE_SIZE);
    assert!(!graph.shapes[1].to_string().contains("width:"));
}

#[test]
fn shape_fonts_round_trip_without_creating_children_or_members() {
    for kind in ["rectangle", "oval", "class", "sql-table", "text"] {
        let src = format!(
            r##"a: Label {{ shape: {kind}; style: {{font-size: 28; font-color: "#e31234"}} }}"##
        );
        let g = parse(&src).unwrap();
        assert_eq!(g.shapes.len(), 1);
        let s = &g.shapes[0];
        assert_eq!(s.font.size, Some(28));
        assert_eq!(s.font.color.as_deref(), Some("#e31234"));
        let code = s.to_string();
        assert_eq!(code.matches("style.font-size: 28").count(), 1);
        assert_eq!(code.matches("style.font-color:").count(), 1);
        assert_eq!(parse(&code).unwrap().shapes, g.shapes);
    }
    let g =
        parse("box: { child: Hello }\nbox.child.style.font-color: red\nbox.style.font-size: 30")
            .unwrap();
    assert_eq!(g.shapes.len(), 2);
    assert_eq!(g.shapes[0].font.size, Some(30));
    assert_eq!(g.shapes[1].font.color.as_deref(), Some("red"));
}
