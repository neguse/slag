// targets: spirv hlsl metal
// A search along a ray begins in the shader, so the host has nothing to put into a parameter for it.
struct Search { uint steps; RayQuery<RAY_FLAG_NONE> query; }
struct Found { uint steps; }

RayQuery<RAY_FLAG_NONE> open;
RayQuery<RAY_FLAG_NONE> several[2];
ConstantBuffer<Search> search;
RWStructuredBuffer<Found> found;
static RayQuery<RAY_FLAG_NONE> own;

[shader("compute")]
[numthreads(1, 1, 1)]
void count(uniform Search first, uniform RayQuery<RAY_FLAG_NONE> next, uniform uint scale)
{
    found[0].steps = search.steps + first.steps * scale + own.CommittedStatus() + next.CommittedStatus();
}
