// targets: glsl hlsl wgsl
// A reference leads to the variable itself. HLSL and GLSL give each parameter a copy, and WGSL refuses such a call.

RWStructuredBuffer<uint> result;

uint sum(__ref uint a, __ref uint b)
{
    a += 10;
    return b;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint x = id.x, y = id.y;
    // The new value of the first one is that of the second one too.
    result[0] = sum(x, x);
    result[1] = x;
}
