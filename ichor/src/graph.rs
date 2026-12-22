//! Graph invariants, traversal helpers, YAML conversion, and node CRUD operations.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Graph, GraphNode, NodeInput};
use crate::yaml::{Node, TaskDocument};

fn normalize_opt_str(val: Option<String>) -> Option<String> {
    val.filter(|s| !s.trim().is_empty())
}

fn normalize_subtask_ids(val: Option<Vec<i64>>) -> Option<Vec<i64>> {
    let mut seen = BTreeSet::new();
    let deduped: Vec<i64> = val
        .unwrap_or_default()
        .into_iter()
        .filter(|id| seen.insert(*id))
        .collect();
    if deduped.is_empty() {
        None
    } else {
        Some(deduped)
    }
}

fn validate_no_cycles(node_ids: &BTreeSet<i64>, nodes: &[GraphNode]) -> Result<(), String> {
    let adj: BTreeMap<i64, &[i64]> = nodes
        .iter()
        .filter_map(|n| n.subtask_ids.as_deref().map(|ids| (n.id, ids)))
        .collect();
    // 1 = visiting (on DFS stack), 2 = finished.
    let mut state: BTreeMap<i64, u8> = BTreeMap::new();
    let mut stack: Vec<(i64, usize)> = Vec::new();

    for &start in node_ids {
        if state.contains_key(&start) {
            continue;
        }
        state.insert(start, 1);
        stack.push((start, 0));

        while let Some((curr, next_idx)) = stack.last_mut() {
            let children = adj.get(curr).copied().unwrap_or(&[]);
            if *next_idx < children.len() {
                let child = children[*next_idx];
                *next_idx += 1;
                match state.get(&child).copied() {
                    Some(1) => {
                        return Err(format!(
                            "Cycle detected involving nodes {curr} and {child}."
                        ));
                    }
                    Some(2) => {}
                    _ => {
                        state.insert(child, 1);
                        stack.push((child, 0));
                    }
                }
            } else {
                state.insert(*curr, 2);
                stack.pop();
            }
        }
    }

    Ok(())
}

impl Graph {
    /// Build and validate a DAG from a list of nodes.
    ///
    /// Deduplicates `subtask_ids` (preserving first-seen order), constructs
    /// deterministic `BTreeMap` adjacency and reverse adjacency lists, fills
    /// `parent_ids` on every node, and computes sorted `root_ids`.
    ///
    /// Rejects duplicate node IDs, self-loops, dangling `subtask_ids`, and any
    /// cycle (including non-root and pure cycles).
    pub fn try_from_nodes(nodes: Vec<GraphNode>) -> Result<Self, String> {
        let mut node_ids: BTreeSet<i64> = BTreeSet::new();
        let mut normalized_nodes: Vec<GraphNode> = Vec::with_capacity(nodes.len());

        for mut node in nodes {
            if !node_ids.insert(node.id) {
                return Err(format!("Duplicate node id {}.", node.id));
            }
            node.subtask_ids = normalize_subtask_ids(node.subtask_ids);
            normalized_nodes.push(node);
        }

        for node in &normalized_nodes {
            if let Some(ref subtask_ids) = node.subtask_ids {
                for &sub_id in subtask_ids {
                    if sub_id == node.id {
                        return Err(format!(
                            "Node {} cannot reference itself as a subtask.",
                            node.id
                        ));
                    }
                    if !node_ids.contains(&sub_id) {
                        return Err(format!(
                            "Node {} references nonexistent subtask id {sub_id}.",
                            node.id
                        ));
                    }
                }
            }
        }

        validate_no_cycles(&node_ids, &normalized_nodes)?;

        let mut graph = Graph {
            nodes: normalized_nodes,
            adjacency: BTreeMap::new(),
            reverse_adjacency: BTreeMap::new(),
            root_ids: Vec::new(),
        };
        graph.rebuild_indexes();
        Ok(graph)
    }

    /// Recompute `adjacency`, `reverse_adjacency`, `parent_ids`, and sorted `root_ids`
    /// from the authoritative `nodes` vector and each node's `subtask_ids`.
    pub fn rebuild_indexes(&mut self) {
        let mut adjacency: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        let mut reverse_adjacency: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        let mut referenced_ids: BTreeSet<i64> = BTreeSet::new();

        for node in &self.nodes {
            if let Some(ref subtask_ids) = node.subtask_ids
                && !subtask_ids.is_empty()
            {
                adjacency.insert(node.id, subtask_ids.clone());
                for sub_id in subtask_ids {
                    referenced_ids.insert(*sub_id);
                    let parents = reverse_adjacency.entry(*sub_id).or_default();
                    if !parents.contains(&node.id) {
                        parents.push(node.id);
                    }
                }
            }
        }

        for parents in reverse_adjacency.values_mut() {
            parents.sort_unstable();
        }

        for node in &mut self.nodes {
            node.parent_ids = reverse_adjacency.get(&node.id).cloned();
        }

        let mut root_ids: Vec<i64> = self
            .nodes
            .iter()
            .filter(|n| !referenced_ids.contains(&n.id))
            .map(|n| n.id)
            .collect();
        root_ids.sort_unstable();
        root_ids.dedup();

        self.adjacency = adjacency;
        self.reverse_adjacency = reverse_adjacency;
        self.root_ids = root_ids;
    }

    /// Parse a YAML task document into a validated `Graph`.
    pub fn from_yaml(yaml: &str) -> Result<Self, String> {
        let doc: TaskDocument =
            serde_yaml::from_str(yaml).map_err(|e| format!("YAML error: {e}"))?;
        let graph_nodes = GraphBuilder::nodes_from_yaml(doc.nodes);
        Self::try_from_nodes(graph_nodes)
    }

    /// Serialize this graph into the human-readable YAML `TaskDocument` schema.
    pub fn to_yaml(&self) -> Result<String, String> {
        let nodes: Vec<Node> = self
            .nodes
            .iter()
            .map(|node| Node {
                id: node.id,
                name: node.name.clone(),
                details: node.details.clone(),
                deadline: node.deadline.clone(),
                important: node.important,
                done: node.done,
                subtask_ids: node.subtask_ids.clone().unwrap_or_default(),
            })
            .collect();

        let doc = TaskDocument { nodes };
        serde_yaml::to_string(&doc).map_err(|e| format!("YAML serialization error: {e}"))
    }

    /// Get children of a node by its id.
    pub fn get_children(&self, node_id: i64) -> Vec<&GraphNode> {
        if let Some(child_ids) = self.adjacency.get(&node_id) {
            child_ids
                .iter()
                .filter_map(|id| self.nodes.iter().find(|n| n.id == *id))
                .collect()
        } else {
            Vec::new()
        }
    }

    /// Get parents of a node by its id.
    pub fn get_parents(&self, node_id: i64) -> Vec<&GraphNode> {
        if let Some(parent_ids) = self.reverse_adjacency.get(&node_id) {
            parent_ids
                .iter()
                .filter_map(|id| self.nodes.iter().find(|n| n.id == *id))
                .collect()
        } else {
            Vec::new()
        }
    }

    /// Get a node by its id.
    pub fn get_node(&self, node_id: i64) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == node_id)
    }

    /// Get a mutable reference to a node by its id.
    pub fn get_node_mut(&mut self, node_id: i64) -> Option<&mut GraphNode> {
        self.nodes.iter_mut().find(|n| n.id == node_id)
    }

    /// Get all root nodes in deterministic `root_ids` order.
    pub fn get_root_nodes(&self) -> Vec<&GraphNode> {
        self.root_ids
            .iter()
            .filter_map(|id| self.nodes.iter().find(|n| n.id == *id))
            .collect()
    }

    /// Serialize the graph to pretty JSON string.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("JSON error: {e}"))
    }

    /// Deserialize a graph from JSON string.
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("JSON error: {e}"))
    }

    /// Check whether `target_id` is reachable from `start_id` following `adjacency`.
    fn can_reach(&self, start_id: i64, target_id: i64) -> bool {
        let mut stack = vec![start_id];
        let mut visited = BTreeSet::new();
        while let Some(curr) = stack.pop() {
            if curr == target_id {
                return true;
            }
            if !visited.insert(curr) {
                continue;
            }
            if let Some(children) = self.adjacency.get(&curr) {
                for &child in children {
                    if !visited.contains(&child) {
                        stack.push(child);
                    }
                }
            }
        }
        false
    }

    /// Add a new node to the graph.
    ///
    /// If `parent_id` is `Some`, the new node becomes a child of that parent.
    /// If `parent_id` is `None`, the new node is added as a root.
    ///
    /// Returns the ID of the newly created node.
    pub fn add_node(&mut self, parent_id: Option<i64>, input: NodeInput) -> Result<i64, String> {
        if input.name.trim().is_empty() {
            return Err("Task name cannot be empty.".to_string());
        }

        let new_id = match self.nodes.iter().map(|n| n.id).max() {
            Some(max_id) => max_id
                .checked_add(1)
                .ok_or_else(|| "Cannot allocate new node ID: i64 overflow.".to_string())?,
            None => 1,
        };

        if let Some(pid) = parent_id
            && !self.nodes.iter().any(|n| n.id == pid)
        {
            return Err(format!("Parent node with id {pid} not found"));
        }

        let subtask_ids = normalize_subtask_ids(input.subtask_ids);
        if let Some(ref proposed) = subtask_ids {
            for &child_id in proposed {
                if child_id == new_id {
                    return Err("A task cannot be a subtask of itself.".to_string());
                }
                if !self.nodes.iter().any(|n| n.id == child_id) {
                    return Err(format!("Subtask node with id {child_id} not found"));
                }
                if let Some(pid) = parent_id
                    && self.can_reach(child_id, pid)
                {
                    return Err("Cannot add subtask: would create a cycle.".to_string());
                }
            }
        }

        let new_node = GraphNode {
            id: new_id,
            name: input.name,
            details: normalize_opt_str(input.details),
            deadline: normalize_opt_str(input.deadline),
            important: input.important,
            done: input.done,
            subtask_ids,
            parent_ids: None,
            collapsed: false,
        };

        if let Some(pid) = parent_id
            && let Some(parent) = self.nodes.iter_mut().find(|n| n.id == pid)
        {
            let subtasks = parent.subtask_ids.get_or_insert_with(Vec::new);
            if !subtasks.contains(&new_id) {
                subtasks.push(new_id);
            }
        }

        self.nodes.push(new_node);
        self.rebuild_indexes();
        Ok(new_id)
    }

    /// Update an existing node's editable fields, enforcing DAG invariants and
    /// rebuilding `adjacency`, `reverse_adjacency`, `parent_ids`, and `root_ids`.
    pub fn update_node(&mut self, node_id: i64, input: NodeInput) -> Result<(), String> {
        if !self.nodes.iter().any(|n| n.id == node_id) {
            return Err(format!("Node with id {node_id} not found"));
        }
        if input.name.trim().is_empty() {
            return Err("Task name cannot be empty.".to_string());
        }

        let subtask_ids = normalize_subtask_ids(input.subtask_ids);
        if let Some(ref proposed) = subtask_ids {
            for &child_id in proposed {
                if child_id == node_id {
                    return Err("A task cannot be a subtask of itself.".to_string());
                }
                if !self.nodes.iter().any(|n| n.id == child_id) {
                    return Err(format!("Subtask node with id {child_id} not found"));
                }
                if self.can_reach(child_id, node_id) {
                    return Err("Cannot add subtask: would create a cycle.".to_string());
                }
            }
        }

        if let Some(node) = self.get_node_mut(node_id) {
            node.name = input.name;
            node.details = normalize_opt_str(input.details);
            node.deadline = normalize_opt_str(input.deadline);
            node.important = input.important;
            node.done = input.done;
            node.subtask_ids = subtask_ids;
        }

        self.rebuild_indexes();
        Ok(())
    }

    /// Toggle whether a node's subtasks are collapsed.
    pub fn toggle_collapse(&mut self, node_id: i64, collapsed: bool) -> Result<(), String> {
        let Some(node) = self.get_node_mut(node_id) else {
            return Err(format!("Node with id {node_id} not found"));
        };
        node.collapsed = collapsed;
        Ok(())
    }

    /// Delete a node from the graph.
    ///
    /// Algorithm (DAG-aware):
    /// 1. Reject if the node is a root (roots cannot be deleted)
    /// 2. Find all parents and children of the node being deleted
    /// 3. Re-map each child to ALL parents (DAG fan-out)
    /// 4. Remove the node and clean up adjacency lists / rebuild `root_ids`
    pub fn delete_node(&mut self, node_id: i64) -> Result<(), String> {
        let Some(target) = self.nodes.iter().find(|n| n.id == node_id) else {
            return Err(format!("Node with id {node_id} not found"));
        };

        if self.root_ids.contains(&node_id) {
            return Err(format!(
                "Cannot delete root node '{}'. Root nodes cannot be removed.",
                target.name
            ));
        }

        let children: Vec<i64> = self.adjacency.get(&node_id).cloned().unwrap_or_default();
        let parents: Vec<i64> = self
            .reverse_adjacency
            .get(&node_id)
            .cloned()
            .unwrap_or_default();

        // Re-map each child to ALL parents (DAG fan-out).
        for child_id in &children {
            for parent_id in &parents {
                if let Some(parent_node) = self.nodes.iter_mut().find(|n| n.id == *parent_id) {
                    let subtasks = parent_node.subtask_ids.get_or_insert_with(Vec::new);
                    if !subtasks.contains(child_id) {
                        subtasks.push(*child_id);
                    }
                }
            }
        }

        self.nodes.retain(|n| n.id != node_id);
        for node in &mut self.nodes {
            if let Some(ref mut subtasks) = node.subtask_ids {
                subtasks.retain(|&sid| sid != node_id);
                if subtasks.is_empty() {
                    node.subtask_ids = None;
                }
            }
        }

        self.rebuild_indexes();
        Ok(())
    }
}

/// Builder to construct `GraphNode` values from parsed YAML data.
pub struct GraphBuilder;

impl GraphBuilder {
    /// Convert a list of YAML `Node` structs into `GraphNode` structs.
    pub fn nodes_from_yaml(nodes: Vec<Node>) -> Vec<GraphNode> {
        nodes
            .into_iter()
            .map(|node| GraphNode {
                id: node.id,
                name: node.name,
                details: node.details,
                deadline: node.deadline,
                important: node.important,
                done: node.done,
                subtask_ids: if node.subtask_ids.is_empty() {
                    None
                } else {
                    Some(node.subtask_ids)
                },
                parent_ids: None, // Populated by Graph::try_from_nodes
                collapsed: false,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node(id: i64, name: &str, subtasks: Vec<i64>) -> GraphNode {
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
            collapsed: false,
        }
    }

    fn input(name: &str) -> NodeInput {
        NodeInput {
            name: name.to_string(),
            ..Default::default()
        }
    }

    fn build_graph_from_yaml_str(yaml: &str) -> Graph {
        Graph::from_yaml(yaml).expect("Failed to parse YAML")
    }

    #[test]
    fn test_delete_non_root_node_basic() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
    subtask_ids: [2]
  - id: 2
    name: B
    subtask_ids: [3]
  - id: 3
    name: C
"#;
        let mut graph = build_graph_from_yaml_str(yaml);

        assert!(graph.root_ids.contains(&1));
        assert!(!graph.root_ids.contains(&2));
        assert!(!graph.root_ids.contains(&3));
        assert_eq!(graph.nodes.len(), 3);

        graph.delete_node(2).expect("Failed to delete B");

        assert_eq!(graph.nodes.len(), 2);
        assert!(graph.root_ids.contains(&1));
        assert!(!graph.root_ids.contains(&3));

        let a_node = graph.get_node(1).expect("A should exist");
        assert!(
            a_node
                .subtask_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&3))
        );

        let c_node = graph.get_node(3).expect("C should exist");
        assert!(
            c_node
                .parent_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&1))
        );
    }

    #[test]
    fn test_delete_root_node_rejected() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
    subtask_ids: [2]
  - id: 2
    name: B
"#;
        let mut graph = build_graph_from_yaml_str(yaml);
        let err = graph.delete_node(1).unwrap_err();
        assert!(err.contains("Cannot delete root node"));
    }

    #[test]
    fn test_delete_nonexistent_node() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
  - id: 2
    name: B
"#;
        let mut graph = build_graph_from_yaml_str(yaml);
        let err = graph.delete_node(999).unwrap_err();
        assert!(err.contains("not found"));
    }

    #[test]
    fn test_delete_remapping_children_to_all_parents() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
    subtask_ids: [3]
  - id: 2
    name: B
    subtask_ids: [3]
  - id: 3
    name: C
    subtask_ids: [4]
  - id: 4
    name: D
"#;
        let mut graph = build_graph_from_yaml_str(yaml);
        graph.delete_node(3).expect("Failed to delete C");

        assert_eq!(graph.nodes.len(), 3);
        assert!(
            graph
                .get_node(1)
                .unwrap()
                .subtask_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&4))
        );
        assert!(
            graph
                .get_node(2)
                .unwrap()
                .subtask_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&4))
        );
        let d_parents = graph.get_node(4).unwrap().parent_ids.as_ref().unwrap();
        assert!(d_parents.contains(&1));
        assert!(d_parents.contains(&2));
    }

    #[test]
    fn test_delete_node_with_multiple_parents() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
    subtask_ids: [3]
  - id: 2
    name: B
    subtask_ids: [3, 4]
  - id: 3
    name: C
    subtask_ids: [4]
  - id: 4
    name: D
"#;
        let mut graph = build_graph_from_yaml_str(yaml);
        graph.delete_node(3).expect("Failed to delete C");

        assert_eq!(graph.nodes.len(), 3);
        let d_parents = graph.get_node(4).unwrap().parent_ids.as_ref().unwrap();
        assert!(d_parents.contains(&1));
        assert!(d_parents.contains(&2));

        let b_subtasks = graph.get_node(2).unwrap().subtask_ids.as_ref().unwrap();
        assert_eq!(b_subtasks.iter().filter(|&&id| id == 4).count(), 1);
    }

    #[test]
    fn test_delete_leaf_node() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
    subtask_ids: [2]
  - id: 2
    name: B
"#;
        let mut graph = build_graph_from_yaml_str(yaml);
        graph.delete_node(2).expect("Failed to delete B");

        assert_eq!(graph.nodes.len(), 1);
        assert!(
            graph
                .get_node(1)
                .unwrap()
                .subtask_ids
                .as_ref()
                .is_none_or(Vec::is_empty)
        );
        assert!(!graph.adjacency.contains_key(&1));
    }

    #[test]
    fn test_delete_middle_of_deep_chain() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
    subtask_ids: [2]
  - id: 2
    name: B
    subtask_ids: [3]
  - id: 3
    name: C
    subtask_ids: [4]
  - id: 4
    name: D
    subtask_ids: [5]
  - id: 5
    name: E
"#;
        let mut graph = build_graph_from_yaml_str(yaml);
        graph.delete_node(3).expect("Failed to delete C");

        assert_eq!(graph.nodes.len(), 4);
        assert!(
            graph
                .get_node(2)
                .unwrap()
                .subtask_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&4))
        );
        assert!(
            graph
                .get_node(4)
                .unwrap()
                .parent_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&2))
        );
    }

    #[test]
    fn test_delete_single_root_node_fails() {
        let yaml = "nodes:\n  - id: 1\n    name: OnlyNode\n";
        let mut graph = build_graph_from_yaml_str(yaml);
        assert!(graph.delete_node(1).is_err());
    }

    #[test]
    fn test_delete_updates_adjacency_correctly() {
        let yaml = r#"
nodes:
  - id: 1
    name: A
    subtask_ids: [2]
  - id: 2
    name: B
    subtask_ids: [3, 4]
  - id: 3
    name: C
  - id: 4
    name: D
"#;
        let mut graph = build_graph_from_yaml_str(yaml);
        graph.delete_node(2).expect("Failed to delete B");

        assert_eq!(graph.nodes.len(), 3);
        let a_adj = graph.adjacency.get(&1).expect("A adjacency");
        assert!(a_adj.contains(&3));
        assert!(a_adj.contains(&4));
        assert!(!graph.adjacency.contains_key(&2));
        assert!(!graph.reverse_adjacency.contains_key(&2));
    }

    #[test]
    fn test_create_first_node_in_empty_graph() {
        let mut graph = Graph::default();
        let id = graph.add_node(None, input("First task")).unwrap();

        assert_eq!(id, 1);
        assert_eq!(graph.root_ids, vec![1]);
        let node = graph.nodes.first().unwrap();
        assert_eq!(node.name, "First task");
        assert!(node.parent_ids.is_none());
        assert!(!node.collapsed);
    }

    #[test]
    fn test_create_child_node() {
        let mut graph = Graph::try_from_nodes(vec![
            make_node(1, "Parent", vec![2]),
            make_node(2, "Child", vec![]),
        ])
        .unwrap();

        let id = graph.add_node(Some(1), input("Sibling")).unwrap();
        assert_eq!(id, 3);
        assert_eq!(graph.nodes.len(), 3);
        assert!(!graph.root_ids.contains(&id));
        assert!(
            graph
                .get_node(1)
                .unwrap()
                .subtask_ids
                .as_ref()
                .unwrap()
                .contains(&3)
        );
        assert!(
            graph
                .get_node(id)
                .unwrap()
                .parent_ids
                .as_ref()
                .unwrap()
                .contains(&1)
        );
        assert!(graph.adjacency.get(&1).unwrap().contains(&3));
        assert!(graph.reverse_adjacency.get(&3).unwrap().contains(&1));
    }

    #[test]
    fn test_create_node_with_full_fields() {
        let mut graph = Graph::default();
        let id = graph
            .add_node(
                None,
                NodeInput {
                    name: "Big project".into(),
                    details: Some("Build the thing".into()),
                    deadline: Some("2025-12-31".into()),
                    important: Some(true),
                    done: None,
                    subtask_ids: None,
                },
            )
            .unwrap();

        let node = graph.get_node(id).unwrap();
        assert_eq!(node.name, "Big project");
        assert_eq!(node.details, Some("Build the thing".into()));
        assert_eq!(node.deadline, Some("2025-12-31".into()));
        assert_eq!(node.important, Some(true));
        assert_eq!(node.done, None);
        assert!(!node.collapsed);
    }

    #[test]
    fn test_create_node_fails_with_invalid_parent() {
        let mut graph = Graph::try_from_nodes(vec![
            make_node(1, "Root", vec![2]),
            make_node(2, "C", vec![]),
        ])
        .unwrap();
        let err = graph.add_node(Some(999), input("Orphan")).unwrap_err();
        assert!(err.contains("999"));
        assert_eq!(graph.nodes.len(), 2);
    }

    #[test]
    fn test_create_node_auto_id_skips_existing_ids() {
        let mut graph =
            Graph::try_from_nodes(vec![make_node(1, "A", vec![]), make_node(3, "C", vec![])])
                .unwrap();
        let id = graph.add_node(None, input("B")).unwrap();
        assert_eq!(id, 4);
    }

    #[test]
    fn test_create_node_with_subtask_ids_adopts_existing_roots() {
        let mut graph = Graph::try_from_nodes(vec![
            make_node(1, "Root", vec![]),
            make_node(2, "Child A", vec![]),
            make_node(3, "Child B", vec![]),
        ])
        .unwrap();

        let id = graph
            .add_node(
                Some(1),
                NodeInput {
                    name: "Middle".into(),
                    subtask_ids: Some(vec![2, 3, 2]),
                    ..Default::default()
                },
            )
            .unwrap();

        assert_eq!(graph.get_node(id).unwrap().subtask_ids, Some(vec![2, 3]));
        assert_eq!(graph.root_ids, vec![1]);
        assert_eq!(graph.get_node(2).unwrap().parent_ids, Some(vec![id]));
        assert_eq!(graph.get_node(3).unwrap().parent_ids, Some(vec![id]));
        assert_eq!(graph.reverse_adjacency.get(&2), Some(&vec![id]));
        assert_eq!(graph.reverse_adjacency.get(&3), Some(&vec![id]));
        assert_eq!(graph.adjacency.get(&id), Some(&vec![2, 3]));
    }

    #[test]
    fn test_create_with_nonexistent_subtask_ids_rejected() {
        let mut graph = Graph::try_from_nodes(vec![make_node(1, "Root", vec![])]).unwrap();
        let err = graph
            .add_node(
                Some(1),
                NodeInput {
                    name: "Middle".into(),
                    subtask_ids: Some(vec![99, 100]),
                    ..Default::default()
                },
            )
            .unwrap_err();
        assert!(err.contains("99"));
        assert_eq!(graph.nodes.len(), 1);
        assert!(!graph.reverse_adjacency.contains_key(&99));
    }

    #[test]
    fn test_create_node_rejects_cycles_blank_name_and_id_overflow() {
        let mut graph = Graph::try_from_nodes(vec![
            make_node(1, "Root", vec![2]),
            make_node(2, "Child", vec![]),
        ])
        .unwrap();

        // Blank name rejected (parity with update_node).
        let err = graph.add_node(None, input("   ")).unwrap_err();
        assert!(err.contains("empty"));

        // Creating node 3 under 2 with subtask 1 would form 1 -> 2 -> 3 -> 1.
        let err = graph
            .add_node(
                Some(2),
                NodeInput {
                    name: "Cycle".into(),
                    subtask_ids: Some(vec![1]),
                    ..Default::default()
                },
            )
            .unwrap_err();
        assert!(err.contains("cycle"));
        assert_eq!(graph.nodes.len(), 2);

        // Overflow at i64::MAX returns an error instead of panicking/wrapping.
        let mut max_graph =
            Graph::try_from_nodes(vec![make_node(i64::MAX, "Max", vec![])]).unwrap();
        let err = max_graph.add_node(None, input("Overflow")).unwrap_err();
        assert!(err.contains("overflow"));
    }

    #[test]
    fn test_create_node_with_done_field() {
        let mut graph = Graph::default();
        let id_done = graph
            .add_node(
                None,
                NodeInput {
                    name: "Done".into(),
                    done: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();
        let id_open = graph
            .add_node(
                None,
                NodeInput {
                    name: "Open".into(),
                    done: Some(false),
                    ..Default::default()
                },
            )
            .unwrap();
        let id_none = graph.add_node(None, input("None")).unwrap();

        assert_eq!(graph.get_node(id_done).unwrap().done, Some(true));
        assert_eq!(graph.get_node(id_open).unwrap().done, Some(false));
        assert_eq!(graph.get_node(id_none).unwrap().done, None);
    }

    #[test]
    fn test_create_multiple_roots_sorted() {
        let mut graph = Graph::default();
        let id1 = graph.add_node(None, input("Root A")).unwrap();
        let id2 = graph.add_node(None, input("Root B")).unwrap();
        assert_eq!(graph.root_ids, vec![id1, id2]);
        assert!(graph.get_node(id1).unwrap().parent_ids.is_none());
        assert!(graph.get_node(id2).unwrap().parent_ids.is_none());
    }

    #[test]
    fn test_try_from_nodes_populates_parent_ids_dedups_subtasks_and_sorts_roots() {
        let graph = Graph::try_from_nodes(vec![
            make_node(5, "Root 5", vec![10, 10]),
            make_node(1, "Root 1", vec![]),
            make_node(10, "Child", vec![]),
        ])
        .unwrap();
        assert_eq!(graph.root_ids, vec![1, 5]);
        assert_eq!(graph.get_node(5).unwrap().subtask_ids, Some(vec![10]));
        assert_eq!(graph.adjacency.get(&5), Some(&vec![10]));
        assert_eq!(graph.get_node(10).unwrap().parent_ids, Some(vec![5]));
        assert_eq!(graph.get_node(5).unwrap().parent_ids, None);
    }

    #[test]
    fn test_try_from_nodes_rejects_invalid_graphs() {
        // Duplicate node IDs.
        let err = Graph::try_from_nodes(vec![
            make_node(1, "First", vec![]),
            make_node(1, "Second", vec![]),
        ])
        .unwrap_err();
        assert!(err.contains("Duplicate node id 1"));

        // Dangling subtask ref.
        let err = Graph::try_from_nodes(vec![make_node(1, "Root", vec![99])]).unwrap_err();
        assert!(err.contains("99"));

        // Self-loop on non-root.
        let err = Graph::try_from_nodes(vec![
            make_node(1, "Root", vec![2]),
            make_node(2, "SelfLoop", vec![2]),
        ])
        .unwrap_err();
        assert!(err.contains("itself"));

        // Non-root cycle: 1 -> 2 -> 3 -> 2.
        let err = Graph::try_from_nodes(vec![
            make_node(1, "Root", vec![2]),
            make_node(2, "B", vec![3]),
            make_node(3, "C", vec![2]),
        ])
        .unwrap_err();
        assert!(err.contains("Cycle"));

        // Pure cycle: 1 -> 2 -> 1 (no roots).
        let err =
            Graph::try_from_nodes(vec![make_node(1, "A", vec![2]), make_node(2, "B", vec![1])])
                .unwrap_err();
        assert!(err.contains("Cycle"));
    }

    #[test]
    fn test_update_node_rebuilds_indexes_and_rejects_cycles() {
        let mut graph = Graph::try_from_nodes(vec![
            make_node(1, "A", vec![2]),
            make_node(2, "B", vec![3]),
            make_node(3, "C", vec![]),
            make_node(4, "D", vec![]),
        ])
        .unwrap();

        // Reject self-cycle.
        let err = graph
            .update_node(
                2,
                NodeInput {
                    name: "B".into(),
                    subtask_ids: Some(vec![2]),
                    ..Default::default()
                },
            )
            .unwrap_err();
        assert!(err.contains("itself"));

        // Reject indirect cycle (C -> A when A -> B -> C).
        let err = graph
            .update_node(
                3,
                NodeInput {
                    name: "C".into(),
                    subtask_ids: Some(vec![1]),
                    ..Default::default()
                },
            )
            .unwrap_err();
        assert!(err.contains("cycle"));

        // Valid update attaches D under B and deduplicates subtask IDs.
        graph
            .update_node(
                2,
                NodeInput {
                    name: "B updated".into(),
                    details: Some("   ".into()),
                    subtask_ids: Some(vec![3, 4, 3]),
                    important: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();

        let b = graph.get_node(2).unwrap();
        assert_eq!(b.name, "B updated");
        assert_eq!(b.details, None);
        assert_eq!(b.subtask_ids, Some(vec![3, 4]));
        assert_eq!(b.important, Some(true));
        assert_eq!(graph.adjacency.get(&2), Some(&vec![3, 4]));
        assert_eq!(graph.reverse_adjacency.get(&4), Some(&vec![2]));
        assert_eq!(graph.get_node(4).unwrap().parent_ids, Some(vec![2]));
        assert_eq!(graph.root_ids, vec![1]);
    }

    #[test]
    fn test_update_node_rejects_empty_name_and_missing_node() {
        let mut graph = Graph::try_from_nodes(vec![make_node(1, "A", vec![])]).unwrap();
        assert!(graph.update_node(99, input("X")).is_err());
        assert!(graph.update_node(1, input("   ")).is_err());
    }

    #[test]
    fn test_yaml_and_json_roundtrip_preserve_node_data() {
        let yaml = r#"
nodes:
  - id: 1
    name: Build Taskman
    details: The big project
    deadline: "2025-12-31"
    important: true
    done: true
    subtask_ids: [2]
  - id: 2
    name: Rust Core
    done: false
    subtask_ids: []
"#;
        let graph = build_graph_from_yaml_str(yaml);
        let json = graph.to_json().unwrap();
        let restored = Graph::from_json(&json).unwrap();
        assert_eq!(restored, graph);

        let yaml_out = restored.to_yaml().unwrap();
        let doc: TaskDocument = serde_yaml::from_str(&yaml_out).unwrap();
        assert_eq!(doc.nodes.len(), 2);
        assert_eq!(doc.nodes[0].name, "Build Taskman");
        assert_eq!(doc.nodes[0].done, Some(true));
        assert_eq!(doc.nodes[1].done, Some(false));
    }

    #[test]
    fn test_yaml_parse_edge_cases() {
        assert!(Graph::from_yaml("").is_err());
        assert!(Graph::from_yaml("garbage: true").is_err());
        assert!(Graph::from_yaml("nodes:\n  - id: 1\n").is_err());

        let empty = Graph::from_yaml("nodes: []").unwrap();
        assert!(empty.nodes.is_empty());
        assert!(empty.root_ids.is_empty());
    }

    #[test]
    fn test_delete_child_then_add_replacement() {
        let mut graph = Graph::try_from_nodes(vec![
            make_node(1, "A", vec![2, 3]),
            make_node(2, "B", vec![]),
            make_node(3, "C", vec![]),
        ])
        .unwrap();
        graph.delete_node(2).unwrap();
        let new_id = graph.add_node(Some(1), input("D")).unwrap();

        let subs = graph.get_node(1).unwrap().subtask_ids.as_ref().unwrap();
        assert!(!subs.contains(&2));
        assert!(subs.contains(&3));
        assert!(subs.contains(&new_id));
        assert!(!graph.adjacency.get(&1).unwrap().contains(&2));
        assert!(graph.adjacency.get(&1).unwrap().contains(&new_id));
    }

    #[test]
    fn test_delete_keeps_sorted_indexes_and_drops_empty_entries() {
        let mut graph = Graph::try_from_nodes(vec![
            make_node(10, "Root10", vec![5]),
            make_node(2, "Root2", vec![5]),
            make_node(5, "Middle", vec![7]),
            make_node(7, "Leaf", vec![]),
        ])
        .unwrap();
        graph.delete_node(5).unwrap();
        assert_eq!(graph.get_node(7).unwrap().parent_ids, Some(vec![2, 10]));
        assert_eq!(graph.reverse_adjacency.get(&7), Some(&vec![2, 10]));
        assert!(!graph.adjacency.contains_key(&5));
        assert!(!graph.reverse_adjacency.contains_key(&5));

        graph.delete_node(7).unwrap();
        assert_eq!(graph.get_node(10).unwrap().subtask_ids, None);
        assert_eq!(graph.get_node(2).unwrap().subtask_ids, None);
        assert!(graph.adjacency.is_empty());
        assert!(graph.reverse_adjacency.is_empty());
    }

    #[test]
    fn test_read_helpers() {
        let graph = Graph::try_from_nodes(vec![
            make_node(1, "P1", vec![3]),
            make_node(2, "P2", vec![3]),
            make_node(3, "Child", vec![]),
        ])
        .unwrap();
        assert_eq!(graph.get_children(1).len(), 1);
        assert!(graph.get_children(3).is_empty());
        assert_eq!(graph.get_parents(3).len(), 2);
        assert!(graph.get_parents(1).is_empty());
        assert_eq!(graph.get_root_nodes().len(), 2);
        assert!(graph.get_node(42).is_none());
    }

    #[test]
    fn test_determinism_across_rebuilds() {
        let nodes = vec![
            make_node(7, "G", vec![]),
            make_node(2, "B", vec![7]),
            make_node(9, "I", vec![7]),
            make_node(1, "A", vec![]),
        ];
        let a = Graph::try_from_nodes(nodes.clone())
            .unwrap()
            .to_json()
            .unwrap();
        let b = Graph::try_from_nodes(nodes).unwrap().to_json().unwrap();
        assert_eq!(a, b);
    }
}
