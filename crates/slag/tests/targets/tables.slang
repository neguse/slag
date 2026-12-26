// targets: spirv metal-3.2 wgsl glsl hlsl-6.6 dxil-6.6
// Apple's compiler reads numbers of less than 32 bits from a wrong place when they lie in arrays inside of other arrays of a constant.
// It can also mix up lists that a program assigns as a whole, so a variable that only holds constants is a number here.

struct Bone
{
    half weights[3];
    bool isFixed;
    float3 at;
}
static const Bone bones[2] =
{
    { { 0.5h, 0.25h, 0.25h }, true, { 1, 2, 3 } },
    { { 1, 0, 0 }, false, { 4, 5, 6 } }
};
// Nobody writes it, so it is a constant too.
static float scales[3] = { 1, 2, 4 };
RWStructuredBuffer<float> o;

[noinline]
float sum(Bone b)
{
    return b.isFixed ? b.at.x : b.weights[0] + b.weights[1] + b.weights[2];
}

[shader("compute")]
[numthreads(4, 1, 1)]
void search(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x, k = id.y;
    const float2 kernel[3] = { { 0, 1 }, { 1, 0 }, { 1, 1 } };
    float steps[4];
    if (i == 0)
        steps = { 1, 2, 3, 4 };
    else
        steps = { 5, 6, 7, 8 };
    float steep[2] = { 1, 2 };
    for (uint n = 0; n < k; n++)
        steep = { 3, 4 };
    // Some numbers are the same in both.
    float falloff[3] = { 1, 2, 4 };
    if (k == 1)
        falloff = { 1, 3, 4 };
    const half row[3] = bones[i % 2].weights;

    o[8 * i] = bones[i % 2].weights[k % 3];
    o[8 * i + 1] = bones[i % 2].isFixed ? bones[k % 2].at[i % 3] : scales[k % 3];
    o[8 * i + 2] = kernel[(i + k) % 3].y;
    o[8 * i + 3] = steps[k % 4];
    o[8 * i + 4] = steep[k % 2];
    o[8 * i + 5] = sum(bones[k % 2]);
    o[8 * i + 6] = bones[1].weights[0];
    o[8 * i + 7] = falloff[k % 3] * row[k % 3];
}
