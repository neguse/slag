// targets: spirv metal glsl wgsl hlsl
// Apple's compiler runs a loop once for all threads if they all do the same in it, and mixes up what the loop hands on.
// Such a loop gets a way out that no thread takes, but that the compiler has to ask each thread for.

StructuredBuffer<uint> given;
RWStructuredBuffer<uint> found;

// The caller tells a function which condition no thread fulfils.
uint last(uint count, uint wanted)
{
    uint before = 0;
    uint x = given[0];
    for (uint i = 0; i < count; i++)
    {
        if (given[i] == wanted)
            break;
        before = x + 7;
        x = x * 3 + 1;
    }
    return before;
}

// Each thread adds up something else, so that the loop stays with the threads anyway.
uint own(uint count, uint thread)
{
    uint sum = 0;
    for (uint i = 0; i < count; i++)
        sum = sum * 3 + given[i + thread];
    return sum;
}

// The compiler writes out the few rounds of this one.
uint few()
{
    uint x = 1;
    for (uint i = 0; i < 4; i++)
        x = x * given[i] + 1;
    return x;
}

[shader("compute")]
[numthreads(8, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    found[id.x] = last(given[1], given[2]) + own(given[3], id.x) + few();
}

// A stage that has no number of its own asks for one.
[shader("fragment")]
float4 shade(float4 color : COLOR) : SV_Target
{
    return color * last(given[4], given[5]);
}
