mod edge;
mod importer;
mod node;
mod shap;
mod vars;

pub use edge::{ArrowType, Direction, EdgeLayout, IrEdge};
pub use node::IrNode;
pub use shap::D2Shape;
pub use vars::{CustomVar, D2_THEMES, D2Vars, LayoutEngine};

use eframe::egui;

/// 全域圖表設定（對應 D2 的 vars / 頂層屬性）
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DiagramConfig {
    pub direction: Option<Direction>,
    pub vars: D2Vars,
}

/// 整份 D2 圖表的頂層 IR
#[derive(Clone, Debug)]
pub struct D2Ir {
    pub config: DiagramConfig,
    pub nodes: Vec<IrNode>,
    pub edges: Vec<IrEdge>,
}

impl Default for D2Ir {
    fn default() -> Self {
        Self {
            config: DiagramConfig::default(),
            nodes: vec![
                //IrNode::new("client", "Web Client", D2Shape::Rectangle, None, 60.0, 80.0),
                //IrNode::new("db", "PostgreSQL", D2Shape::Cylinder, None, 280.0, 80.0),
            ],
            edges: vec![
                // IrEdge {
                //     id: "edge_0".into(),
                //     from: "client".into(),
                //     to: "db".into(),
                //     label: "Query".into(),
                //     arrow: ArrowType::Forward,
                //     animated: true,
                //     stroke: None,
                //     stroke_width: None,
                // }
            ],
        }
    }
}

impl D2Ir {
    /// Lowering (Codegen)：將整棵 IR 樹編譯為標準、乾淨的 .d2 原始碼
    pub fn to_d2_code(&self) -> String {
        let mut out = Vec::new();

        // 1. 輸出全域設定
        if let Some(dir) = self.config.direction {
            out.push(format!("direction: {}", dir.as_d2()));
        }
        if let Some(vars_block) = self.config.vars.to_d2_code() {
            out.push(vars_block);
        }

        if !out.is_empty() {
            out.push(String::new());
        }

        // 2. 直接複用每個節點自己的 to_d2_code(0)
        for node in &self.nodes {
            out.push(node.to_d2_code(0));
        }

        if !self.nodes.is_empty() && !self.edges.is_empty() {
            out.push(String::new());
        }

        // 3. 輸出所有連線（自動解析容器內的點號路徑）
        for edge in &self.edges {
            out.push(self.format_edge(edge));
        }

        out.join("\n")
    }

    fn format_edge(&self, edge: &IrEdge) -> String {
        let from_path =
            Self::resolve_node_path(&self.nodes, &edge.from).unwrap_or_else(|| edge.from.clone());
        let to_path =
            Self::resolve_node_path(&self.nodes, &edge.to).unwrap_or_else(|| edge.to.clone());
        edge.to_d2_code(&from_path, &to_path)
    }

    /// 遞迴解析節點的完整 D2 點號路徑（例如在 vpc 內的 web -> "vpc.web"）
    pub fn resolve_node_path(nodes: &[IrNode], target_id: &str) -> Option<String> {
        for node in nodes {
            if node.id == target_id {
                return Some(node.id.clone());
            }
            if let Some(sub_path) = Self::resolve_node_path(&node.children, target_id) {
                return Some(format!("{}.{}", node.id, sub_path));
            }
        }
        None
    }

    /// 檢查整個圖表中是否已存在指定 ID 的物件
    pub fn has_node_id(&self, target_id: &str) -> bool {
        Self::has_node_id_in(&self.nodes, target_id)
    }

    fn has_node_id_in(nodes: &[IrNode], target_id: &str) -> bool {
        nodes
            .iter()
            .any(|n| n.id == target_id || Self::has_node_id_in(&n.children, target_id))
    }

    /// 產生保證不與現有物件重複的亂數 obj name（供新增物件小窗使用）
    pub fn next_random_node_id(&self, seed: u64) -> String {
        let mut attempt = 0u64;
        loop {
            let hash = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(attempt.wrapping_mul(1442695040888963407) ^ 0x9e3779b9);
            let suffix = (hash >> 32) & 0xfff;
            let name = format!("obj_{suffix:03x}");
            if !self.has_node_id(&name) {
                return name;
            }
            attempt += 1;
        }
    }

    /// 取得所有標記為 is_container == true 的容器清單 (id, label)
    pub fn list_containers(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        Self::collect_containers(&self.nodes, &mut out);
        out
    }

    fn collect_containers(nodes: &[IrNode], out: &mut Vec<(String, String)>) {
        for n in nodes {
            if n.is_container {
                out.push((n.id.clone(), n.label.clone()));
            }
            Self::collect_containers(&n.children, out);
        }
    }

    /// 將指定節點移動到目標容器內（若 target_container_id 為 None 則移回最頂層）
    pub fn move_node_to_container(&mut self, node_id: &str, target_container_id: Option<&str>) {
        if target_container_id == Some(node_id) {
            return;
        }
        if let Some(mut extracted) = Self::extract_node(&mut self.nodes, node_id) {
            match target_container_id {
                Some(parent_id) => {
                    extracted.offset = egui::vec2(24.0, 44.0);
                    if !Self::insert_into_container(&mut self.nodes, parent_id, extracted.clone()) {
                        self.nodes.push(extracted);
                    }
                }
                None => {
                    extracted.offset = egui::vec2(60.0, 60.0);
                    self.nodes.push(extracted);
                }
            }
        }
    }

    fn extract_node(nodes: &mut Vec<IrNode>, target_id: &str) -> Option<IrNode> {
        if let Some(pos) = nodes.iter().position(|n| n.id == target_id) {
            return Some(nodes.remove(pos));
        }
        for n in nodes.iter_mut() {
            if let Some(found) = Self::extract_node(&mut n.children, target_id) {
                return Some(found);
            }
        }
        None
    }

    fn insert_into_container(nodes: &mut [IrNode], parent_id: &str, child: IrNode) -> bool {
        for n in nodes.iter_mut() {
            if n.id == parent_id {
                n.is_container = true;
                n.children.push(child);
                return true;
            }
            if Self::insert_into_container(&mut n.children, parent_id, child.clone()) {
                return true;
            }
        }
        false
    }

    /// 計算畫布上有多少個節點或連線正在引用 `${key}`
    pub fn count_var_refs(&self, key: &str) -> usize {
        let token = format!("${{{key}}}");
        let node_refs = Self::count_var_in_nodes(&self.nodes, &token);
        let edge_refs = self
            .edges
            .iter()
            .filter(|e| e.label.contains(&token))
            .count();
        node_refs + edge_refs
    }

    fn count_var_in_nodes(nodes: &[IrNode], token: &str) -> usize {
        let mut count = 0;
        for n in nodes {
            if n.label.contains(token) || n.fill_color.as_deref().is_some_and(|c| c.contains(token))
            {
                count += 1;
            }
            count += Self::count_var_in_nodes(&n.children, token);
        }
        count
    }

    /// 遞迴尋找並修改指定 ID 的節點
    pub fn update_node<F: FnMut(&mut IrNode)>(&mut self, target_id: &str, mut f: F) -> bool {
        Self::update_node_rec(&mut self.nodes, target_id, &mut f)
    }

    fn update_node_rec<F: FnMut(&mut IrNode)>(
        nodes: &mut [IrNode],
        target_id: &str,
        f: &mut F,
    ) -> bool {
        for n in nodes.iter_mut() {
            if n.id == target_id {
                f(n);
                return true;
            }
            if Self::update_node_rec(&mut n.children, target_id, f) {
                return true;
            }
        }
        false
    }

    /// 切換節點的容器狀態（關閉容器時，自動把內部子節點安全釋放回最外層）
    pub fn set_node_container(&mut self, target_id: &str, is_container: bool) {
        let mut released_children = Vec::new();
        self.update_node(target_id, |node| {
            node.is_container = is_container;
            if !is_container && !node.children.is_empty() {
                released_children.append(&mut node.children);
            }
        });
        for (i, mut child) in released_children.into_iter().enumerate() {
            child.offset = egui::vec2(60.0 + i as f32 * 30.0, 140.0);
            self.nodes.push(child);
        }
    }

    /// 遞迴刪除節點（同時把內部子節點釋放回外層，並清除斷開的連線）
    pub fn remove_node_safe(&mut self, target_id: &str) {
        if let Some(removed) = Self::extract_node(&mut self.nodes, target_id) {
            for mut child in removed.children {
                child.offset += removed.offset;
                self.nodes.push(child);
            }
        }
        self.edges
            .retain(|e| e.from != target_id && e.to != target_id);
    }
    pub fn find_parent_id(&self, target_id: &str) -> Option<String> {
        Self::find_parent_rec(&self.nodes, target_id)
    }

    fn find_parent_rec(nodes: &[IrNode], target_id: &str) -> Option<String> {
        for n in nodes {
            if n.children.iter().any(|c| c.id == target_id) {
                return Some(n.id.clone());
            }
            if let Some(found) = Self::find_parent_rec(&n.children, target_id) {
                return Some(found);
            }
        }
        None
    }
}
