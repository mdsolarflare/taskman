//! Reingold-Tilford hierarchical tree layout engine (ported from `layout.ts`).
//!
//! Adapted for left-to-right trees (`x = depth * horizontal_spacing`), variable
//! node heights, multiple roots, and bounding-box sibling spacing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Graph, GraphNode};

const BASE_NODE_HEIGHT: f64 = 40.0;
const FIELD_HEIGHT_DETAILS: f64 = 28.0;
const FIELD_HEIGHT_DEADLINE: f64 = 24.0;

/// Layout spacing configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub horizontal_spacing: f64,
    pub vertical_spacing: f64,
    pub max_width: f64,
    pub animation_duration: u32,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            horizontal_spacing: 280.0,
            vertical_spacing: 32.0,
            max_width: 1200.0,
            animation_duration: 200,
        }
    }
}

/// Positioned rectangle for one visible node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutNode {
    pub id: i64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Visible directed edge between two laid-out nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutEdge {
    pub from: i64,
    pub to: i64,
}

/// Axis-aligned bounding box of a layout.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LayoutBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub width: f64,
    pub height: f64,
}

/// Complete layout snapshot shared by native and web renderers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LayoutResult {
    pub nodes: BTreeMap<i64, LayoutNode>,
    pub edges: Vec<LayoutEdge>,
    pub bounds: LayoutBounds,
}

#[derive(Debug, Clone, Copy)]
struct RtState {
    prelim: f64,
    depth: usize,
    min_y: f64,
    max_y: f64,
    shift: f64,
}

fn estimate_node_width(node: &GraphNode, horizontal_spacing: f64) -> f64 {
    let name_w = (node.name.chars().count() as f64) * 8.0;
    let max_w = (horizontal_spacing - 32.0).max(200.0);
    (name_w + 32.0).clamp(200.0, max_w)
}

fn estimate_node_height(node: &GraphNode) -> f64 {
    let mut h = BASE_NODE_HEIGHT;
    if node.details.as_deref().is_some_and(|s| !s.is_empty()) {
        h += FIELD_HEIGHT_DETAILS;
    }
    if node.deadline.as_deref().is_some_and(|s| !s.is_empty()) {
        h += FIELD_HEIGHT_DEADLINE;
    }
    h
}

struct Walker<'a> {
    config: &'a LayoutConfig,
    node_map: BTreeMap<i64, &'a GraphNode>,
    rt: BTreeMap<i64, RtState>,
    tree_children: BTreeMap<i64, Vec<i64>>,
}

impl<'a> Walker<'a> {
    /// Assign every reachable visible node at most one layout parent using DFS first-visit.
    ///
    /// All valid roots are seeded at depth 0 before traversal so malformed graphs cannot
    /// overwrite a root's depth or claim it beneath another root.
    fn build_spanning_tree(&mut self, root_ids: &[i64]) {
        let mut seeded_roots = Vec::new();
        for &root_id in root_ids {
            if self.node_map.contains_key(&root_id) && !self.rt.contains_key(&root_id) {
                self.rt.insert(
                    root_id,
                    RtState {
                        prelim: 0.0,
                        depth: 0,
                        min_y: 0.0,
                        max_y: 0.0,
                        shift: 0.0,
                    },
                );
                seeded_roots.push(root_id);
            }
        }
        for root_id in seeded_roots {
            self.assign_tree_children(root_id, 0);
        }
    }

    fn assign_tree_children(&mut self, node_id: i64, depth: usize) {
        let Some(node) = self.node_map.get(&node_id).copied() else {
            return;
        };
        if node.collapsed {
            return;
        }
        let Some(ref subtask_ids) = node.subtask_ids else {
            return;
        };

        let mut owned = Vec::new();
        for &child_id in subtask_ids {
            if !self.node_map.contains_key(&child_id) || self.rt.contains_key(&child_id) {
                continue;
            }
            self.rt.insert(
                child_id,
                RtState {
                    prelim: 0.0,
                    depth: depth + 1,
                    min_y: 0.0,
                    max_y: 0.0,
                    shift: 0.0,
                },
            );
            owned.push(child_id);
            self.assign_tree_children(child_id, depth + 1);
        }
        if !owned.is_empty() {
            self.tree_children.insert(node_id, owned);
        }
    }

    fn first_walk(&mut self, node_id: i64) {
        let Some(node) = self.node_map.get(&node_id).copied() else {
            return;
        };

        let child_ids: Vec<i64> = self
            .tree_children
            .get(&node_id)
            .cloned()
            .unwrap_or_default();
        if child_ids.is_empty() {
            let h = estimate_node_height(node);
            if let Some(r) = self.rt.get_mut(&node_id) {
                r.min_y = 0.0;
                r.max_y = h;
            }
            return;
        }

        for &child_id in &child_ids {
            self.first_walk(child_id);
        }

        for pair in child_ids.windows(2) {
            self.ensure_sibling_spacing(pair[0], pair[1]);
        }

        let first_id = child_ids[0];
        let last_id = child_ids[child_ids.len() - 1];
        let (Some(&first), Some(&last), Some(&first_rt), Some(&last_rt)) = (
            self.node_map.get(&first_id),
            self.node_map.get(&last_id),
            self.rt.get(&first_id),
            self.rt.get(&last_id),
        ) else {
            return;
        };
        let first_center = first_rt.shift + first_rt.prelim + estimate_node_height(first) / 2.0;
        let last_center = last_rt.shift + last_rt.prelim + estimate_node_height(last) / 2.0;
        let parent_prelim = (first_center + last_center) / 2.0;

        let mut subtree_min = 0.0;
        let mut subtree_max = estimate_node_height(node);
        for &child_id in &child_ids {
            if let Some(&cr) = self.rt.get(&child_id) {
                subtree_min =
                    f64::min(subtree_min, cr.shift + cr.prelim + cr.min_y - parent_prelim);
                subtree_max =
                    f64::max(subtree_max, cr.shift + cr.prelim + cr.max_y - parent_prelim);
            }
        }

        if let Some(r) = self.rt.get_mut(&node_id) {
            r.prelim = parent_prelim;
            r.min_y = subtree_min;
            r.max_y = subtree_max;
        }
    }

    fn ensure_sibling_spacing(&mut self, earlier_id: i64, later_id: i64) {
        let (Some(&earlier_rt), Some(&later_rt)) =
            (self.rt.get(&earlier_id), self.rt.get(&later_id))
        else {
            return;
        };
        let earlier_bottom = earlier_rt.shift + earlier_rt.prelim + earlier_rt.max_y;
        let later_top = later_rt.shift + later_rt.prelim + later_rt.min_y;
        let needed = earlier_bottom + self.config.vertical_spacing;

        if later_top < needed
            && let Some(r) = self.rt.get_mut(&later_id)
        {
            r.shift += needed - later_top;
        }
    }

    fn apply_shifts(&mut self, node_id: i64, ancestor_accum_shift: f64) {
        let Some(r) = self.rt.get(&node_id).copied() else {
            return;
        };
        let acc_shift = ancestor_accum_shift + r.shift;
        if let Some(entry) = self.rt.get_mut(&node_id) {
            entry.prelim += acc_shift;
        }
        let child_ids: Vec<i64> = self
            .tree_children
            .get(&node_id)
            .cloned()
            .unwrap_or_default();
        for child_id in child_ids {
            self.apply_shifts(child_id, acc_shift);
        }
    }
}

/// Compute node coordinates, visible edges, and bounding box for `graph`.
pub fn compute_layout(graph: &Graph, config: &LayoutConfig) -> LayoutResult {
    let node_map: BTreeMap<i64, &GraphNode> = graph.nodes.iter().map(|n| (n.id, n)).collect();
    let mut walker = Walker {
        config,
        node_map,
        rt: BTreeMap::new(),
        tree_children: BTreeMap::new(),
    };

    walker.build_spanning_tree(&graph.root_ids);

    for (i, &root_id) in graph.root_ids.iter().enumerate() {
        if !walker.rt.contains_key(&root_id) {
            continue;
        }
        walker.first_walk(root_id);

        if i > 0 {
            let prev_root_id = graph.root_ids[i - 1];
            if let (Some(&prev_root), Some(&prev_rt), Some(&curr_rt)) = (
                walker.node_map.get(&prev_root_id),
                walker.rt.get(&prev_root_id),
                walker.rt.get(&root_id),
            ) {
                let prev_bottom = prev_rt.prelim + prev_rt.shift + prev_rt.max_y;
                let gap = estimate_node_height(prev_root) + config.vertical_spacing;
                let curr_top = curr_rt.prelim + curr_rt.shift + curr_rt.min_y;
                let needed = prev_bottom + gap;
                if curr_top < needed
                    && let Some(entry) = walker.rt.get_mut(&root_id)
                {
                    entry.shift += needed - curr_top;
                }
            }
        }
    }

    for &root_id in &graph.root_ids {
        walker.apply_shifts(root_id, 0.0);
    }

    let mut nodes = BTreeMap::new();
    for (&node_id, &r) in &walker.rt {
        if let Some(&node) = walker.node_map.get(&node_id) {
            nodes.insert(
                node_id,
                LayoutNode {
                    id: node_id,
                    x: (r.depth as f64) * config.horizontal_spacing,
                    y: r.prelim,
                    width: estimate_node_width(node, config.horizontal_spacing),
                    height: estimate_node_height(node),
                },
            );
        }
    }

    let mut edges = Vec::new();
    for &node_id in walker.rt.keys() {
        let Some(&node) = walker.node_map.get(&node_id) else {
            continue;
        };
        if node.collapsed {
            continue;
        }
        if let Some(ref subtask_ids) = node.subtask_ids {
            for &child_id in subtask_ids {
                if walker.rt.contains_key(&child_id) {
                    edges.push(LayoutEdge {
                        from: node_id,
                        to: child_id,
                    });
                }
            }
        }
    }

    let bounds = get_layout_bounds(&nodes);
    LayoutResult {
        nodes,
        edges,
        bounds,
    }
}

/// Compute the tight axis-aligned bounding box around positioned nodes.
pub fn get_layout_bounds(nodes: &BTreeMap<i64, LayoutNode>) -> LayoutBounds {
    let mut iter = nodes.values();
    let Some(first) = iter.next() else {
        return LayoutBounds::default();
    };
    let mut min_x = first.x;
    let mut min_y = first.y;
    let mut max_x = first.x + first.width;
    let mut max_y = first.y + first.height;

    for n in iter {
        min_x = f64::min(min_x, n.x);
        min_y = f64::min(min_y, n.y);
        max_x = f64::max(max_x, n.x + n.width);
        max_y = f64::max(max_y, n.y + n.height);
    }

    LayoutBounds {
        min_x,
        min_y,
        max_x,
        max_y,
        width: max_x - min_x,
        height: max_y - min_y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: i64, name: &str, subtasks: Vec<i64>, collapsed: bool) -> GraphNode {
        GraphNode {
            id,
            name: name.to_string(),
            details: None,
            deadline: None,
            important: None,
            done: None,
            subtask_ids: if subtasks.is_empty() {
                None
            } else {
                Some(subtasks)
            },
            parent_ids: None,
            collapsed,
        }
    }

    fn assert_no_same_depth_overlaps(layout: &LayoutResult, config: &LayoutConfig) {
        let mut by_depth: BTreeMap<i64, Vec<&LayoutNode>> = BTreeMap::new();
        for n in layout.nodes.values() {
            let depth = (n.x / config.horizontal_spacing).round() as i64;
            by_depth.entry(depth).or_default().push(n);
        }
        for mut arr in by_depth.into_values() {
            arr.sort_by(|a, b| a.y.total_cmp(&b.y));
            for pair in arr.windows(2) {
                assert!(
                    pair[1].y >= pair[0].y + pair[0].height,
                    "overlap between node {} (bottom {}) and node {} (top {})",
                    pair[0].id,
                    pair[0].y + pair[0].height,
                    pair[1].id,
                    pair[1].y
                );
            }
        }
    }

    #[test]
    fn single_leaf_node() {
        let graph = Graph::try_from_nodes(vec![node(1, "Root", vec![], false)]).unwrap();
        let layout = compute_layout(&graph, &LayoutConfig::default());
        assert_eq!(layout.nodes.len(), 1);
        let root = &layout.nodes[&1];
        assert_eq!(root.x, 0.0);
        assert_eq!(root.y, 0.0);
    }

    #[test]
    fn root_with_two_children_centered() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3], false),
            node(2, "Child A", vec![], false),
            node(3, "Child B", vec![], false),
        ])
        .unwrap();
        let layout = compute_layout(&graph, &LayoutConfig::default());
        let root = &layout.nodes[&1];
        let a = &layout.nodes[&2];
        let b = &layout.nodes[&3];

        assert_eq!(root.x, 0.0);
        assert_eq!(a.x, 280.0);
        assert_eq!(b.x, 280.0);
        assert_eq!(
            root.y,
            ((a.y + a.height / 2.0) + (b.y + b.height / 2.0)) / 2.0
        );
        assert!(b.y > a.y);
    }

    #[test]
    fn multiple_roots_stacked() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "A", vec![], false),
            node(2, "B", vec![], false),
            node(3, "C", vec![], false),
        ])
        .unwrap();
        let layout = compute_layout(&graph, &LayoutConfig::default());
        assert!(layout.nodes[&2].y > layout.nodes[&1].y);
        assert!(layout.nodes[&3].y > layout.nodes[&2].y);
    }

    #[test]
    fn back_edge_does_not_loop() {
        // Construct manually to include a back-edge bypassing try_from_nodes validation.
        let mut graph = Graph {
            nodes: vec![
                node(1, "Root", vec![2], false),
                node(2, "Child", vec![1], false),
            ],
            adjacency: BTreeMap::new(),
            reverse_adjacency: BTreeMap::new(),
            root_ids: vec![1],
        };
        graph.rebuild_indexes();
        graph.root_ids = vec![1];

        let layout = compute_layout(&graph, &LayoutConfig::default());
        assert_eq!(layout.nodes.len(), 2);
        assert_eq!(layout.nodes[&1].x, 0.0);
        assert_eq!(layout.nodes[&2].x, 280.0);
        assert_eq!(layout.edges.len(), 2);
    }

    #[test]
    fn collapsed_hides_children() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3], true),
            node(2, "A", vec![], false),
            node(3, "B", vec![], false),
        ])
        .unwrap();
        let layout = compute_layout(&graph, &LayoutConfig::default());
        assert_eq!(layout.nodes.len(), 1);
        assert!(layout.nodes.contains_key(&1));
        assert!(layout.edges.is_empty());
    }

    #[test]
    fn bounds_empty_and_non_empty() {
        assert_eq!(get_layout_bounds(&BTreeMap::new()), LayoutBounds::default());
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2], false),
            node(2, "Child", vec![], false),
        ])
        .unwrap();
        let layout = compute_layout(&graph, &LayoutConfig::default());
        assert!(layout.bounds.width > 0.0);
        assert!(layout.bounds.height > 0.0);
    }

    #[test]
    fn variable_node_height() {
        let mut detailed = node(2, "Detailed", vec![], false);
        detailed.details = Some("Has details".into());
        detailed.deadline = Some("2026-05-01T00:00:00Z".into());

        let graph =
            Graph::try_from_nodes(vec![node(1, "Simple", vec![], false), detailed]).unwrap();
        let layout = compute_layout(&graph, &LayoutConfig::default());
        assert!(layout.nodes[&2].height > layout.nodes[&1].height);
    }

    #[test]
    fn no_same_depth_overlaps_many_siblings() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3, 4], false),
            node(2, "P1", vec![], false),
            node(3, "P2", vec![5, 6, 7, 8, 9], false),
            node(4, "P3", vec![10, 11], false),
            node(5, "Q1", vec![], false),
            node(6, "Q2", vec![], false),
            node(7, "Q3", vec![], false),
            node(8, "Q4", vec![], false),
            node(9, "Q5", vec![], false),
            node(10, "R1", vec![], false),
            node(11, "R2", vec![], false),
        ])
        .unwrap();
        let config = LayoutConfig::default();
        let layout = compute_layout(&graph, &config);
        assert_no_same_depth_overlaps(&layout, &config);
    }

    #[test]
    fn parent_bounds_include_self_height() {
        let mut tall = node(3, "B", vec![4], false);
        tall.details = Some("Tall node".into());
        tall.deadline = Some("2026-05-01".into());
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3], false),
            node(2, "A", vec![], false),
            tall,
            node(4, "C1", vec![], false),
        ])
        .unwrap();
        let layout = compute_layout(&graph, &LayoutConfig::default());
        let a = &layout.nodes[&2];
        let b = &layout.nodes[&3];
        let c1 = &layout.nodes[&4];
        assert!(b.y >= a.y + a.height + 32.0);
        assert!(c1.y >= a.y + a.height);
    }

    #[test]
    fn custom_horizontal_spacing() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2], false),
            node(2, "Child", vec![], false),
        ])
        .unwrap();
        let config = LayoutConfig {
            horizontal_spacing: 400.0,
            ..Default::default()
        };
        let layout = compute_layout(&graph, &config);
        assert_eq!(layout.nodes[&2].x, 400.0);
    }

    #[test]
    fn empty_graph() {
        let layout = compute_layout(&Graph::default(), &LayoutConfig::default());
        assert!(layout.nodes.is_empty());
        assert!(layout.edges.is_empty());
        assert_eq!(layout.bounds, LayoutBounds::default());
    }

    #[test]
    fn diamond_places_shared_child_once() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3], false),
            node(2, "A", vec![4], false),
            node(3, "B", vec![4], false),
            node(4, "C", vec![], false),
        ])
        .unwrap();
        let config = LayoutConfig::default();
        let layout = compute_layout(&graph, &config);
        assert_eq!(layout.nodes.len(), 4);
        assert_eq!(layout.nodes[&4].x, 560.0);
        assert_no_same_depth_overlaps(&layout, &config);
    }

    #[test]
    fn diamond_with_subtree_preserves_exact_vertical_spacing() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3], false),
            node(2, "A", vec![4], false),
            node(3, "B", vec![4], false),
            node(4, "C", vec![5, 6], false),
            node(5, "D", vec![], false),
            node(6, "E", vec![], false),
        ])
        .unwrap();
        let config = LayoutConfig::default();
        let layout = compute_layout(&graph, &config);

        assert_eq!(layout.nodes.len(), 6);
        let c = &layout.nodes[&4];
        let d = &layout.nodes[&5];
        let e = &layout.nodes[&6];
        assert_eq!(e.y - (d.y + d.height), config.vertical_spacing);
        assert_eq!(c.y, ((d.y + d.height / 2.0) + (e.y + e.height / 2.0)) / 2.0);
        assert!(layout.edges.contains(&LayoutEdge { from: 2, to: 4 }));
        assert!(layout.edges.contains(&LayoutEdge { from: 3, to: 4 }));
        assert_no_same_depth_overlaps(&layout, &config);
    }

    #[test]
    fn chained_diamonds_do_not_compound_shifts() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3], false),
            node(2, "A1", vec![4], false),
            node(3, "B1", vec![4], false),
            node(4, "C1", vec![5, 6], false),
            node(5, "A2", vec![7], false),
            node(6, "B2", vec![7], false),
            node(7, "C2", vec![8, 9], false),
            node(8, "G", vec![], false),
            node(9, "H", vec![], false),
        ])
        .unwrap();
        let config = LayoutConfig::default();
        let layout = compute_layout(&graph, &config);

        let g = &layout.nodes[&8];
        let h = &layout.nodes[&9];
        assert_eq!(h.y - (g.y + g.height), config.vertical_spacing);
        assert_no_same_depth_overlaps(&layout, &config);
    }

    #[test]
    fn unequal_depth_shared_child_places_once_and_draws_all_edges() {
        let config = LayoutConfig::default();
        for root_children in [vec![2, 4], vec![4, 2]] {
            let graph = Graph::try_from_nodes(vec![
                node(1, "Root", root_children, false),
                node(2, "A", vec![3], false),
                node(3, "B", vec![4], false),
                node(4, "C", vec![5, 6], false),
                node(5, "D", vec![], false),
                node(6, "E", vec![], false),
            ])
            .unwrap();
            let layout = compute_layout(&graph, &config);
            assert_eq!(layout.nodes.len(), 6);
            assert!(layout.edges.contains(&LayoutEdge { from: 1, to: 4 }));
            assert!(layout.edges.contains(&LayoutEdge { from: 3, to: 4 }));
            let d = &layout.nodes[&5];
            let e = &layout.nodes[&6];
            assert_eq!(e.y - (d.y + d.height), config.vertical_spacing);
            assert_no_same_depth_overlaps(&layout, &config);
        }
    }

    #[test]
    fn shared_child_shown_when_first_parent_collapsed() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Root", vec![2, 3], false),
            node(2, "Collapsed A", vec![4], true),
            node(3, "Expanded B", vec![4], false),
            node(4, "Shared C", vec![], false),
        ])
        .unwrap();
        let config = LayoutConfig::default();
        let layout = compute_layout(&graph, &config);
        assert_eq!(layout.nodes.len(), 4);
        assert_eq!(layout.nodes[&4].x, config.horizontal_spacing * 2.0);
        assert!(!layout.edges.contains(&LayoutEdge { from: 2, to: 4 }));
        assert!(layout.edges.contains(&LayoutEdge { from: 3, to: 4 }));
        assert_no_same_depth_overlaps(&layout, &config);
    }

    #[test]
    fn node_width_grows_and_clamps_below_horizontal_spacing() {
        let graph = Graph::try_from_nodes(vec![
            node(1, "Short", vec![2, 3], false),
            node(2, "Twenty-five char task nm!", vec![], false),
            node(
                3,
                "An extraordinarily long task title that must clamp cleanly inside its column",
                vec![],
                false,
            ),
        ])
        .unwrap();
        let config = LayoutConfig::default();
        let layout = compute_layout(&graph, &config);
        assert_eq!(layout.nodes[&1].width, 200.0);
        assert!(layout.nodes[&2].width > 200.0);
        assert!(layout.nodes[&2].width <= config.horizontal_spacing - 32.0);
        assert_eq!(layout.nodes[&3].width, config.horizontal_spacing - 32.0);
    }
}
