// targets: metal glsl hlsl-6.6
// Other code hands arrays of resources to these functions, also inside of structs.

struct Atlas { Texture2D<float4> pages[3]; SamplerState smooth; float scale; }

export float4 pick(Texture2D<float4> images[2], uint i, uint2 at) { return images[i][at]; }
export float4 page(Atlas atlas, uint i, float2 at)
{
    return atlas.pages[i].SampleLevel(atlas.smooth, at, 0) * atlas.scale;
}
export float shadow(Texture2D<float> depth, SamplerComparisonState compared[2], uint i, float3 at)
{
    return depth.SampleCmpLevelZero(compared[i], at.xy, at.z);
}
