// targets: hlsl-6.8
// Direct3D has nothing for these. HLSL can go to other devices, so there it is only a warning.

RWStructuredBuffer<uint> results;
RWStructuredBuffer<uint> counted;
globallycoherent RWStructuredBuffer<uint> coherent;
FeedbackTexture2D<SAMPLER_FEEDBACK_MIN_MIP> feedback;
Texture2D<float4> image;
SamplerState smooth;

[[vk::input_attachment_index(0)]]
SubpassInput<float4> before;

[shader("compute")]
[numthreads(1, 1, 1)]
void prints(uint i : SV_GroupIndex)
{
    printf("%d", i);
    results[i] = i;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void stops(uint i : SV_GroupIndex)
{
    if (results[i] == 0)
        abort();
}

[shader("fragment")]
float4 follows() : SV_Target
{
    return before.SubpassLoad();
}

[shader("compute")]
[numthreads(1, 1, 1)]
void counts(uint i : SV_GroupIndex)
{
    uint at = counted.IncrementCounter();
    results[i] = at + counted.DecrementCounter();
}

[shader("compute")]
[numthreads(1, 1, 1)]
void shares(uint i : SV_GroupIndex)
{
    results[i] = coherent.IncrementCounter();
}

[shader("compute")]
[numthreads(4, 1, 1)]
void notes(uint i : SV_GroupIndex)
{
    feedback.WriteSamplerFeedback(image, smooth, float2(i));
}
