// Arguments that a target writes into its instructions have to be constants.
Texture2D<float4> image;
SamplerState smooth;
RWStructuredBuffer<float4> colors;
uniform int2 chosen;

float4 passed(int2 by) { return image.SampleLevel(smooth, float2(0), 0, by); }
float4 promised(constexpr int2 by) { return image.SampleLevel(smooth, float2(0), 0, by); }

[shader("compute")] [numthreads(1, 1, 1)]
void main(int3 id : SV_DispatchThreadID)
{
    int2 by = int2(1, 2);
    colors[0] = promised(by) + passed(by);
    colors[1] = promised(id.xy);
    colors[2] = image.SampleLevel(smooth, float2(0), 0, chosen + 1);
    if (id.x > 3)
        by = int2(2, 1);
    colors[3] = image.SampleLevel(smooth, float2(0), 0, by);
    for (int i = 0; i < 3; i++)
        colors[4] += image.SampleLevel(smooth, float2(0), 0, int2(i, -i));
    for (int i = 0; i < id.y; i++)
        colors[5] += image.SampleLevel(smooth, float2(0), 0, int2(i, 0));
}
