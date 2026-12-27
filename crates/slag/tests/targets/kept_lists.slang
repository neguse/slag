// targets: spirv metal-3.2 wgsl glsl hlsl-6.6
// Apple's compiler loses what is stored in some lists, and copies of others become zeros.
// Such a list lies in a struct of its own, wherever the program has one of its type.

struct Light
{
    int kind;
    float3 at;
};

struct Lights
{
    float scale;
    Light all[2];
};

RWStructuredBuffer<float> result;

static float offsets[3] = { 0.5, 1, 2 };

[noinline]
Lights near(float3 at)
{
    Lights l;
    l.scale = at.x;
    for (int i = 0; i < 2; i++)
    {
        l.all[i].kind = i;
        l.all[i].at = at * i;
    }
    return l;
}

[noinline]
void add(inout float numbers[4], uint k, float x)
{
    numbers[k] += x;
    offsets[k % 3] += x;
}

[noinline]
float at(float numbers[4], uint k)
{
    return numbers[k] + offsets[k % 3];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void search(uint3 id : SV_DispatchThreadID)
{
    // A branch changes a number.
    float numbers[4] = { 1, 2, 3, 4 };
    if (id.y == 1)
        numbers[1] = 9;
    add(numbers, id.x, 0.25);
    result[0] = at(numbers, id.z);

    // Two variables hold copies of a list that a function returns.
    Light first[2] = near(id).all;
    Light second[2] = first;
    second[1].kind = 7;
    result[1] = first[id.x].at.y + second[id.x].kind;

    // Nobody changes or copies this one.
    float4 corners[3] = { float4(id.x), float4(id.y), float4(id.z) };
    result[2] = corners[id.x].w;
}
