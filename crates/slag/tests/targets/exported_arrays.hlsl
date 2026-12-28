struct SamplerComparisonState_known
{
    SamplerComparisonState one;
};

export
float4 pick(Texture2D<float4> images_0[2L], uint i_0, uint2 at_0)
{
    return images_0[i_0].Load(int3(at_0, int(0)));
}

export
float4 page(Texture2D<float4> atlas_pages_0[3L], SamplerState atlas_smooth_0, float atlas_scale_0, uint i_1, float2 at_1)
{
    return atlas_pages_0[i_1].SampleLevel(atlas_smooth_0, at_1, 0.0f) * atlas_scale_0;
}

export
float shadow(Texture2D<float> depth_0, SamplerComparisonState compared_0[2L], uint i_2, float3 at_2)
{
    return depth_0.SampleCmpLevelZero(compared_0[i_2], at_2.xy, at_2.z);
}
