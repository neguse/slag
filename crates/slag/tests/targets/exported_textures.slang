// targets: metal wgsl glsl hlsl-6.6
// Other code hands textures to these functions, by themselves or inside of structs.

struct Material { float4 tint; Texture2D<float4> color; SamplerState smooth; }
struct Pair { Material first; Material second; float part; }

export float4 shade(Material m, float2 at) { return m.tint * m.color.SampleLevel(m.smooth, at, 0); }

// Every member becomes a parameter of its own, in the order of the source.
export float4 blend(Pair pair, float2 at)
{
    return lerp(shade(pair.first, at), shade(pair.second, at), pair.part);
}

// The level comes from the neighbours of whoever calls it.
export float4 seen(Texture2D<float4> image, SamplerState smooth, float2 at) { return image.Sample(smooth, at); }

// A texture with a sampler of its own is two in most languages.
export float red(Sampler2D<float4> image, float2 at) { return image.SampleLevel(at, 1).r; }

[noinline] float4 kept(Texture2DArray<float4> layers, uint3 at) { return layers[at]; }
export float4 passed_on(Texture2DArray<float4> layers, uint3 at) { return kept(layers, at) * 2; }

export void put(RWTexture2D<float4> image, uint2 at, float4 value) { image[at] = value; }
