// targets: wgsl glsl hlsl-6.6 dxil-6.6
// Other code calls the functions with `export`, and nothing in the program does.

struct Sample { float3 place; bool is_hit; }

RWStructuredBuffer<Sample> samples;
Texture2D<float4> image;

float weight(float3 n) { return max(n.y, 0.1); }

export float shade(Sample s, inout float light)
{
    light += weight(s.place);
    return s.is_hit ? light : 0;
}

export void keep(uint i, Sample s, out Sample old)
{
    old = samples[i];
    samples[i] = s;
}

export float4 texel(uint2 at) { return image[at]; }
