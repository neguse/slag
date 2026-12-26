// targets: hlsl dxil
// Instructions for such products begin with shader model 6.10, which has no nodes any more. So a node calculates them with loops, also when nobody has chosen a model.
import experimental.workgraph;

struct Request
{
    uint place;
};

ByteAddressBuffer weights;
RWStructuredBuffer<float> results;

typedef CoopVecComponentType Kind;

[shader("node")]
[NodeLaunch("thread")]
void run(ThreadNodeInputRecord<Request> wanted)
{
    let place = wanted.Get().place;
    let input = coopVecLoad<4, float>(weights, 0);
    let output = coopVecMatMul<float, 4>(input, Kind::Float32, weights, 64, Kind::Float32, CoopVecMatrixLayout::RowMajor, false, 16);
    results[place] = output[place & 3];
}
