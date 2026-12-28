// Metal gives resources only to entry points, so an exported function takes them from its caller.

RWStructuredBuffer<float> data;
Texture2D<float4> image;
SamplerState smooth;
cbuffer Settings { float scale; }
groupshared float shared[4];

export float4 sees(float2 at) { return image.SampleLevel(smooth, at, 0) * scale; }
export float keeps(uint i)
{
    shared[i & 3] = data[i];
    return shared[0];
}
[noinline] float inner(uint i) { return data[i]; }
export float outer(uint i) { return inner(i) + inner(i + 1); }

// There is no place where a variable stays until the next call.
static int calls = 0;
export int counts() { return ++calls; }
