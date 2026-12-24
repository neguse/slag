// targets: metal wgsl
// The host binds the counter of such a buffer behind the elements.
// These languages have no such buffers, so there the counter is a buffer like others.
struct Job
{
    float3 at;
    uint kind;
}

StructuredBuffer<Job> todo;
AppendStructuredBuffer<Job> later;
RWStructuredBuffer<uint> kinds;

[shader("compute")]
[numthreads(8, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Job job = todo[id.x];
    kinds[id.x] = job.kind;
    if (job.kind > 1)
    {
        job.kind -= 1;
        later.Append(job);
    }
}
