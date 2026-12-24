// targets: hlsl-6.8
import experimental.workgraph;
struct R { uint a; };
RWStructuredBuffer<uint> o;

[shader("node")] [NodeLaunch("thread")]
void before_a_branch([MaxRecords(1)] NodeOutput<R> x)
{
    let r = x.GetThreadNodeOutputRecords(1);
    r.OutputComplete();
    if (o[0] == 0) r.Get().a = 1;
}
[shader("node")] [NodeLaunch("thread")]
void in_a_branch([MaxRecords(1)] NodeOutput<R> x)
{
    let r = x.GetThreadNodeOutputRecords(1);
    if (o[0] == 0) r.OutputComplete();
    r.Get().a = 1;
    r.OutputComplete();
}
[shader("node")] [NodeLaunch("thread")]
void in_a_loop([MaxRecords(1)] NodeOutput<R> x)
{
    let r = x.GetThreadNodeOutputRecords(1);
    for (uint i = 0; i < o[0]; i++) r.OutputComplete();
}
[shader("node")] [NodeLaunch("thread")]
void in_a_case([MaxRecords(1)] NodeOutput<R> x)
{
    let r = x.GetThreadNodeOutputRecords(1);
    switch (o[0])
    {
    case 0: r.OutputComplete();
    case 1: r.Get().a = 2; break;
    default: break;
    }
}
// Nothing is wrong with these two.
[shader("node")] [NodeLaunch("thread")]
void once_on_every_way([MaxRecords(1)] NodeOutput<R> x)
{
    let r = x.GetThreadNodeOutputRecords(1);
    if (o[0] == 0)
    {
        r.OutputComplete();
        return;
    }
    switch (o[1])
    {
    case 0: r.OutputComplete(); break;
    default: r.Get().a = 2; r.OutputComplete(); break;
    }
}
[shader("node")] [NodeLaunch("thread")]
void new_ones_in_each_round([MaxRecords(4)] NodeOutput<R> x)
{
    for (uint i = 0; i < 4; i++)
    {
        let r = x.GetThreadNodeOutputRecords(1);
        r.Get().a = i;
        r.OutputComplete();
    }
}
