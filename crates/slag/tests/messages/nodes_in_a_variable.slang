// targets: hlsl-6.8
import experimental.workgraph;
struct R { uint a; };
RWStructuredBuffer<uint> o;
static NodeOutput<R> last;

void remember() { o[0] = last.IsValid(); }

[shader("node")] [NodeLaunch("thread")]
void keeps(NodeOutput<R> x)
{
    if (o[0] == 0) last = x;
    for (uint i = 0; i < o[1]; i++) remember();
}
