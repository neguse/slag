//! Work graphs: what a node says about itself, and what it receives and gives.

use crate::op::names;
use slag_base::Name;

names! {
    /// Who works on the records that a node receives.
    Launch {
        /// Each record starts a grid of groups.
        Broadcasting "broadcasting",
        /// A group receives several records at once.
        Coalescing "coalescing",
        /// Each record starts one thread.
        Thread "thread",
    }
}

names! {
    /// What a value of a work graph stands for, named as in HLSL.
    NodeKind {
        DispatchInput "DispatchNodeInputRecord",
        ThreadInput "ThreadNodeInputRecord",
        GroupInputs "GroupNodeInputRecords",
        /// Says only how many records there are, because they are empty.
        EmptyInput "EmptyNodeInput",
        /// Another node to which this one can send records.
        Output "NodeOutput",
        OutputArray "NodeOutputArray",
        EmptyOutput "EmptyNodeOutput",
        EmptyOutputArray "EmptyNodeOutputArray",
        /// Records on their way to another node: those of one thread, or those that a group fills together.
        ThreadOutputs "ThreadNodeOutputRecords",
        GroupOutputs "GroupNodeOutputRecords",
    }
}

impl NodeKind {
    pub fn is_input(self) -> bool {
        use NodeKind::*;
        matches!(self, DispatchInput | ThreadInput | GroupInputs | EmptyInput)
    }
    /// Whether it stands for records, and not for a node that gets some.
    pub fn is_records(self) -> bool {
        self.is_input() || matches!(self, NodeKind::ThreadOutputs | NodeKind::GroupOutputs)
    }
    /// Whether the records have no content.
    pub fn is_empty(self) -> bool {
        use NodeKind::*;
        matches!(self, EmptyInput | EmptyOutput | EmptyOutputArray)
    }
    /// What one element of an array of nodes is.
    pub fn elem(self) -> Option<NodeKind> {
        match self {
            NodeKind::OutputArray => Some(NodeKind::Output),
            NodeKind::EmptyOutputArray => Some(NodeKind::EmptyOutput),
            _ => None,
        }
    }
    /// Whether an entry point can have a parameter of this kind. The others exist only inside.
    pub fn is_param(self) -> bool {
        !matches!(self, NodeKind::ThreadOutputs | NodeKind::GroupOutputs)
    }
}

/// How the graph calls a node. Nodes with the same name and different numbers form an array.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NodeId {
    pub name: Name,
    pub index: u32,
}

/// The groups that a record starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    pub size: [u32; 3],
    /// Each record names its own size, and none is larger than this one.
    pub is_limit: bool,
}

/// What an entry point says about itself as a node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Node {
    pub launch: Launch,
    pub grid: Option<Grid>,
    /// The graph calls the node like the entry point if this is missing.
    pub id: Option<NodeId>,
    /// The program can start the node, even if other nodes send records to it.
    pub is_program_entry: bool,
    /// The records that a group receives at most, when the attribute is at the function and not at the parameter.
    pub max_records: Option<u32>,
}

/// What a parameter of a node says about itself in attributes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Port {
    pub max_records: Option<u32>,
    /// The node that gets the records. It is called like the parameter if this is missing.
    pub id: Option<NodeId>,
    pub array_size: Option<u32>,
    /// Some nodes of the array may be missing in the graph.
    pub is_sparse: bool,
}

/// The memory that [`crate::Op::MemoryBarrier`] orders, as bits. The numbers are those of HLSL.
pub mod memory {
    pub const BUFFERS: u32 = 1;
    pub const SHARED: u32 = 2;
    pub const INPUT: u32 = 4;
    pub const OUTPUT: u32 = 8;
    pub const ALL: u32 = BUFFERS | SHARED | INPUT | OUTPUT;
    /// How HLSL calls the parts.
    pub const NAMES: [(u32, &str); 4] = [
        (BUFFERS, "UAV_MEMORY"),
        (SHARED, "GROUP_SHARED_MEMORY"),
        (INPUT, "NODE_INPUT_MEMORY"),
        (OUTPUT, "NODE_OUTPUT_MEMORY"),
    ];
}

/// What [`crate::Op::MemoryBarrier`] waits for, as bits. The numbers are those of HLSL.
pub mod waits {
    /// Only the order of the instructions of one thread is kept.
    pub const NOTHING: u32 = 0;
    pub const GROUP_SYNC: u32 = 1;
    pub const GROUP: u32 = 2;
    pub const DEVICE: u32 = 4;
    pub const ALL: u32 = GROUP_SYNC | GROUP | DEVICE;
    pub const NAMES: [(u32, &str); 3] = [
        (GROUP_SYNC, "GROUP_SYNC"),
        (GROUP, "GROUP_SCOPE"),
        (DEVICE, "DEVICE_SCOPE"),
    ];
}
