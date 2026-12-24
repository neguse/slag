// targets: hlsl-6.8
import experimental.workgraph;
struct R { uint a; };
RWStructuredBuffer<uint> o;
static NodeOutput<R> last;

[shader("node")] [NodeLaunch("thread")]
void by_a_condition([MaxRecords(1)] NodeOutput<R> x, [MaxRecords(1)] NodeOutput<R> y)
{
    let r = (o[0] == 1 ? x : y).GetThreadNodeOutputRecords(1);
    r.Get().a = 3;
    r.OutputComplete();
}
[shader("node")] [NodeLaunch("thread")]
void by_a_loop([MaxRecords(2)] NodeOutput<R> x, [MaxRecords(2)] NodeOutput<R> y)
{
    var n = x;
    for (uint i = 0; i < o[0]; i++)
    {
        let r = n.GetThreadNodeOutputRecords(1);
        r.OutputComplete();
        n = y;
    }
}
[shader("node")] [NodeLaunch("thread")]
void never_given()
{
    NodeOutput<R> x;
    o[0] = x.IsValid();
}
[shader("node")] [NodeLaunch("thread")]
void completed([MaxRecords(1)] EmptyNodeOutput x)
{
    x.ThreadIncrementOutputCount(1);
    x.OutputComplete();
}
