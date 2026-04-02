#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    Red,
    Blue,
    Green,
    Yellow,
    Merge,
    Other(&'static str), // For extensibility
}

/// Declarative Purple operations.
/// These do not mutate global state.
/// They are interpreted later by `Builder::build`.
#[derive(Debug, Clone)]
pub enum Op {
    Node(NodeKind),
    Merge,
    Link,
    Seq(Vec<Op>),
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
}

#[derive(Debug, Clone)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub output: NodeId,
}

impl Graph {
    pub fn print(&self) {
        println!("Nodes:");
        for node in &self.nodes {
            println!("  {:?}: {:?}", node.id, node.kind);
        }

        println!("Edges:");
        for edge in &self.edges {
            println!("  {:?} -> {:?}", edge.from, edge.to);
        }

        println!("Output: {:?}", self.output);
    }
}

#[derive(Debug, Default)]
pub struct Builder {
    next_id: u64,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    stack: Vec<NodeId>,
}

impl Builder {
    pub fn new() -> Self {
        Self {
            next_id: 0,
            nodes: Vec::new(),
            edges: Vec::new(),
            stack: Vec::new(),
        }
    }

    // ===== internals =====

    fn new_node(&mut self, kind: NodeKind) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.push(Node { id, kind });
        id
    }

    fn push(&mut self, id: NodeId) {
        self.stack.push(id);
    }

    fn pop(&mut self) -> NodeId {
        self.stack
            .pop()
            .expect("Purple builder stack underflow")
    }

    fn edge(&mut self, from: NodeId, to: NodeId) {
        self.edges.push(Edge { from, to });
    }

    // ===== interpreter =====

    pub fn build(&mut self, op: Op) {
        match op {
            Op::Node(kind) => {
                let id = self.new_node(kind);
                self.push(id);
            }

            Op::Merge => {
                let right = self.pop();
                let left = self.pop();

                let merge_id = self.new_node(NodeKind::Merge);
                self.edge(left, merge_id);
                self.edge(right, merge_id);

                self.push(merge_id);
            }

            Op::Link => {
                let right = self.pop();
                let left = self.pop();

                self.edge(left, right);
                self.push(right);
            }

            Op::Seq(ops) => {
                for op in ops {
                    self.build(op);
                }
            }
        }
    }

    pub fn stack_len(&self) -> usize {
        self.stack.len()
    }

    pub fn debug_stack(&self) {
        println!("Builder stack: {:?}", self.stack);
    }

    pub fn finalize(self) -> Graph {
        if self.stack.len() != 1 {
            panic!(
                "Purple: invalid graph, stack has {} elements (expected 1)",
                self.stack.len()
            );
        }

        Graph {
            nodes: self.nodes,
            edges: self.edges,
            output: self.stack[0],
        }
    }
}

// ===== public Purple DSL helpers =====

pub fn node(kind: NodeKind) -> Op {
    Op::Node(kind)
}

pub fn red() -> Op {
    Op::Node(NodeKind::Red)
}

pub fn blue() -> Op {
    Op::Node(NodeKind::Blue)
}

pub fn green() -> Op {
    Op::Node(NodeKind::Green)
}

pub fn yellow() -> Op {
    Op::Node(NodeKind::Yellow)
}

pub fn other(name: &'static str) -> Op {
    Op::Node(NodeKind::Other(name))
}

/// Consume the nearest 2 available outputs and create a fan-in node.
pub fn merge() -> Op {
    Op::Merge
}

/// Consume the nearest 2 available outputs and connect lhs -> rhs.
pub fn link() -> Op {
    Op::Link
}

/// Sequential composition in the same builder context.
pub fn purple(a: Op, b: Op) -> Op {
    match (a, b) {
        (Op::Seq(mut left), Op::Seq(right)) => {
            left.extend(right);
            Op::Seq(left)
        }
        (Op::Seq(mut left), right) => {
            left.push(right);
            Op::Seq(left)
        }
        (left, Op::Seq(mut right)) => {
            let mut ops = Vec::with_capacity(1 + right.len());
            ops.push(left);
            ops.append(&mut right);
            Op::Seq(ops)
        }
        (left, right) => Op::Seq(vec![left, right]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_two_sources() {
        let program = purple(red(), purple(blue(), merge()));

        let mut builder = Builder::new();
        builder.build(program);
        let graph = builder.finalize();

        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(graph.edges.len(), 2);
        assert!(matches!(graph.nodes[0].kind, NodeKind::Red));
        assert!(matches!(graph.nodes[1].kind, NodeKind::Blue));
        assert!(matches!(graph.nodes[2].kind, NodeKind::Merge));
    }

    #[test]
    #[should_panic(expected = "Purple builder stack underflow")]
    fn merge_requires_two_inputs() {
        let program = purple(red(), merge());

        let mut builder = Builder::new();
        builder.build(program);
    }

    #[test]
    #[should_panic(expected = "Purple: invalid graph")]
    fn leftover_stack_is_rejected() {
        let program = purple(red(), blue());

        let mut builder = Builder::new();
        builder.build(program);
        let _ = builder.finalize();
    }

    #[test]
    fn link_connects_left_to_right() {
        let program = purple(red(), purple(green(), link()));

        let mut builder = Builder::new();
        builder.build(program);
        let graph = builder.finalize();

        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].from, graph.nodes[0].id);
        assert_eq!(graph.edges[0].to, graph.nodes[1].id);
        assert_eq!(graph.output, graph.nodes[1].id);
    }
}