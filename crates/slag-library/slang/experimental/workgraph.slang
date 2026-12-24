// The module `experimental.workgraph`: shaders that are nodes of a work graph, with the records that they receive and send.
//
// Names, parameters and numbers are those of upstream.
// What the attributes mean is in the compiler, which knows them by the class after the colon.

[ExperimentalModule]
module workgraph;

__attributeTarget(FuncDecl) attribute_syntax [NodeLaunch(mode : String)] : NodeLaunchAttribute;
__attributeTarget(FuncDecl) attribute_syntax [NodeMaxDispatchGrid(x : int, y : int, z : int)] : NodeMaxDispatchGridAttribute;
__attributeTarget(FuncDecl) attribute_syntax [NodeDispatchGrid(x : int, y : int, z : int)] : NodeDispatchGridAttribute;
__attributeTarget(FuncDecl) attribute_syntax [NodeIsProgramEntry] : NodeIsProgramEntryAttribute;
__attributeTarget(FuncDecl) __attributeTarget(ParamDecl) attribute_syntax [MaxRecords(count : int)] : MaxRecordsAttribute;
__attributeTarget(FuncDecl) __attributeTarget(ParamDecl) attribute_syntax [NodeID(name : String, arrayIndex : int = 0)] : NodeIDAttribute;
__attributeTarget(ParamDecl) attribute_syntax [NodeArraySize(count : int)] : NodeArraySizeAttribute;
__attributeTarget(ParamDecl) attribute_syntax [AllowSparseNodes] : AllowSparseNodesAttribute;

#define INPUT(NAME) \
    [__magic("node " #NAME)] [require(hlsl)] \
    public struct NAME<T> \
    { \
        [__op("node_record")] public Ref<T, Access.Read> Get(); \
    }

INPUT(DispatchNodeInputRecord)
INPUT(ThreadNodeInputRecord)

[__magic("node GroupNodeInputRecords")] [require(hlsl)]
public struct GroupNodeInputRecords<T>
{
    [__op("node_count")] public uint Count();
    [__op("node_record")] public Ref<T, Access.Read> Get(uint index = 0);
    public __subscript(uint index) -> T { [__op("node_record")] get; }
}

[__magic("node EmptyNodeInput")] [require(hlsl)]
public struct EmptyNodeInput
{
    [__op("node_count")] public uint Count();
}

#define OUTPUT(NAME) \
    [__magic("node " #NAME)] [require(hlsl)] \
    public struct NAME<T> \
    { \
        [__op("node_record")] public Ref<T> Get(uint index = 0); \
        public __subscript(uint index) -> T { [__op("node_record")] [nonmutating] ref; } \
        [__op("node_complete")] public void OutputComplete(); \
    }

OUTPUT(ThreadNodeOutputRecords)
OUTPUT(GroupNodeOutputRecords)

[__magic("node NodeOutput")] [require(hlsl)]
public struct NodeOutput<T>
{
    [__op("node_is_valid")] public bool IsValid();
    [__op("node_allocate")] public ThreadNodeOutputRecords<T> GetThreadNodeOutputRecords(uint count);
    [__op("node_allocate")] public GroupNodeOutputRecords<T> GetGroupNodeOutputRecords(uint count);
}

[__magic("node NodeOutputArray")] [require(hlsl)]
public struct NodeOutputArray<T>
{
    [__op("node_elem")] public NodeOutput<T> Get(uint index);
    public __subscript(uint index) -> NodeOutput<T> { [__op("node_elem")] get; }
}

[__magic("node EmptyNodeOutput")] [require(hlsl)]
public struct EmptyNodeOutput
{
    [__op("node_is_valid")] public bool IsValid();
    [__op("node_increment.thread")] public void ThreadIncrementOutputCount(uint count);
    [__op("node_increment.group")] public void GroupIncrementOutputCount(uint count);
    [__op("node_complete")] public void OutputComplete();
}

[__magic("node EmptyNodeOutputArray")] [require(hlsl)]
public struct EmptyNodeOutputArray
{
    [__op("node_elem")] public EmptyNodeOutput Get(uint index);
    public __subscript(uint index) -> EmptyNodeOutput { [__op("node_elem")] get; }
}

public enum BarrierMemoryTypeFlags : uint
{
    UAV_MEMORY = 1,
    GROUP_SHARED_MEMORY = 2,
    NODE_INPUT_MEMORY = 4,
    NODE_OUTPUT_MEMORY = 8,
    ALL_MEMORY = 15,
}

public enum BarrierSemanticFlags : uint
{
    REORDER = 0,
    GROUP_SYNC = 1,
    GROUP_SCOPE = 2,
    DEVICE_SCOPE = 4,
}

[require(hlsl, sm_6_8)] [__op("memory_barrier")]
public void Barrier(constexpr BarrierMemoryTypeFlags memoryTypeFlags, constexpr BarrierSemanticFlags semanticFlags);
