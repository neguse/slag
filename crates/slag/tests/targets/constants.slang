// Numbers that the host sets when it makes a pipeline, and numbers in attributes that are calculated.

static const int SLOT = 2;

enum Filter { Box, Tent, Gauss }

[[vk::constant_id(4)]] const int samples = 2 * SLOT;
[[vk::constant_id(1)]] const bool has_shadows = true;
[[vk::constant_id(2)]] const float exposure = 1.5;
[[vk::constant_id(3)]] const Filter filter = Filter.Tent;
// It gets a number that is free, and is zero unless the host sets it.
[SpecializationConstant] const uint seed;

// Calculated when the shader runs.
static const float scale = exposure / samples;

[[vk::binding(SLOT, SLOT - 1)]] RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(8, 1, 1)]
void compute_main(uint3 id: SV_DispatchThreadID)
{
    float sum = 0;
    for (int i = 0; i < samples; i++)
        sum += i * scale;
    if (has_shadows)
        sum *= 0.5;
    switch (filter)
    {
    case Filter.Box:
        break;
    case Filter.Tent:
        sum += 1;
        break;
    default:
        sum = -sum;
        break;
    }
    result[id.x] = sum + (seed & 7);
}
