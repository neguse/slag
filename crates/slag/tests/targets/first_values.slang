// What is known before a shader runs is a constant of the output, also when functions compute it.

struct Light
{
    float3 color;
    float2x2 turn;
    __init(float3 c, float s)
    {
        color = c * s;
        color.xz = color.zy;
        turn = float2x2(s, 0, 1, s);
        turn[1][0] += 1;
    }
}

float[6] squares()
{
    float all[6];
    for (int i = 0; i < 6; i++)
    {
        if (i == 4)
            continue;
        all[i] = i * i;
    }
    all[4] = -1;
    return all;
}

int digits(int n)
{
    int count = 0;
    while (n != 0)
    {
        n /= 10;
        count++;
    }
    return count;
}

static const float4x4 whole = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 };
static const float3x3 corner = float3x3(whole);
static const float3 row = corner[1];
static float table[6] = squares();
static int length = digits(12345);
static Light light = Light(float3(1, 2, 3), 2);

RWStructuredBuffer<float> o;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x;
    light.color[i % 3] += corner[i % 3][2];
    o[4 * i] = light.color[1] + light.turn[i & 1][0];
    o[4 * i + 1] = row[i % 3];
    o[4 * i + 2] = table[i % 6];
    o[4 * i + 3] = length;
}
