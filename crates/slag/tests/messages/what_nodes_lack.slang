// targets: hlsl
// A node draws no pixels, and no shader model has both nodes and cooperative matrices.
import experimental.workgraph;
using namespace linalg;
struct Record { uint number; };
RWStructuredBuffer<float4> results;
FeedbackTexture2D<SAMPLER_FEEDBACK_MIN_MIP> feedback;
Texture2D<float4> image;
SamplerState smooth;

[shader("node")] [NodeLaunch("thread")]
void samples(ThreadNodeInputRecord<Record> i)
{
    results[i.Get().number] = GetRenderTargetSampleCount();
}

[shader("node")] [NodeLaunch("thread")]
void matrices(ThreadNodeInputRecord<Record> i)
{
    let m = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixA>(1);
    results[i.Get().number] = m[0];
}

[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 4, 1)]
void levels(DispatchNodeInputRecord<Record> i, uint2 at : SV_DispatchThreadID)
{
    feedback.WriteSamplerFeedback(image, smooth, float2(at));
}
