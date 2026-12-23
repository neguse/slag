#version 450
#extension GL_NV_shader_texture_footprint : require
#extension GL_ARB_sparse_texture_clamp : require

layout(location = 0) in vec3 uv_0;

layout(location = 1) flat in uint size_0;

layout(binding = 0) uniform texture2D colors_0;

layout(binding = 1) uniform texture3D volume_0;

layout(binding = 2) uniform sampler s_0;

layout(std430, binding = 3) buffer StructuredBuffer_uint_0
{
    uint _data[];
} result_0;

struct _TextureFootprintDatax3C2x3E_0
{
    uvec2 _anchor_0;
    uvec2 _offset_0;
    uvec2 _mask_0;
    uint _lod_0;
    uint _granularity_0;
};

struct TextureFootprintx3C2x3E_0
{
    _TextureFootprintDatax3C2x3E_0 x24base_0;
    bool _isSingleLevel_0;
};

struct _TextureFootprintDatax3C3x3E_0
{
    uvec3 _anchor_1;
    uvec3 _offset_1;
    uvec2 _mask_1;
    uint _lod_1;
    uint _granularity_1;
};

struct TextureFootprintx3C3x3E_0
{
    _TextureFootprintDatax3C3x3E_0 x24base_1;
    bool _isSingleLevel_1;
};

TextureFootprintx3C2x3E_0 queryFootprintCoarse_0(uint granularity_0, vec2 coords_0)
{
    gl_TextureFootprint2DNV _S1;
    bool f_0 = textureFootprintNV(sampler2D(colors_0, s_0), coords_0, int(granularity_0), true, _S1);
    uvec2 f_1 = _S1.anchor;
    uvec2 f_2 = _S1.offset;
    uvec2 f_3 = _S1.mask;
    uint f_4 = _S1.lod;
    uint f_5 = _S1.granularity;
    return TextureFootprintx3C2x3E_0(_TextureFootprintDatax3C2x3E_0(f_1, f_2, f_3, f_4, f_5), f_0);
}

uvec2 get_0(_TextureFootprintDatax3C2x3E_0 this_0)
{
    return this_0._anchor_0;
}

uvec2 get_1(_TextureFootprintDatax3C2x3E_0 this_1)
{
    return this_1._offset_0;
}

uvec2 get_2(_TextureFootprintDatax3C2x3E_0 this_2)
{
    return this_2._mask_0;
}

uint get_3(_TextureFootprintDatax3C2x3E_0 this_3)
{
    return this_3._lod_0;
}

uint get_4(_TextureFootprintDatax3C2x3E_0 this_4)
{
    return this_4._granularity_0;
}

bool get_5(TextureFootprintx3C2x3E_0 this_5)
{
    return this_5._isSingleLevel_0;
}

uint mix_0(TextureFootprintx3C2x3E_0 f_6)
{
    return get_0(f_6.x24base_0).x ^ get_1(f_6.x24base_0).y ^ get_2(f_6.x24base_0).x ^ get_3(f_6.x24base_0) ^ get_4(f_6.x24base_0) ^ uint(get_5(f_6));
}

TextureFootprintx3C2x3E_0 queryFootprintFineBias_0(uint granularity_1, vec2 coords_1, float lodBias_0)
{
    gl_TextureFootprint2DNV _S2;
    bool f_7 = textureFootprintNV(sampler2D(colors_0, s_0), coords_1, int(granularity_1), false, _S2, lodBias_0);
    uvec2 f_8 = _S2.anchor;
    uvec2 f_9 = _S2.offset;
    uvec2 f_10 = _S2.mask;
    uint f_11 = _S2.lod;
    uint f_12 = _S2.granularity;
    return TextureFootprintx3C2x3E_0(_TextureFootprintDatax3C2x3E_0(f_8, f_9, f_10, f_11, f_12), f_7);
}

TextureFootprintx3C2x3E_0 queryFootprintCoarseLevel_0(uint granularity_2, vec2 coords_2, float lod_0)
{
    gl_TextureFootprint2DNV _S3;
    bool f_13 = textureFootprintLodNV(sampler2D(colors_0, s_0), coords_2, lod_0, int(granularity_2), true, _S3);
    uvec2 f_14 = _S3.anchor;
    uvec2 f_15 = _S3.offset;
    uvec2 f_16 = _S3.mask;
    uint f_17 = _S3.lod;
    uint f_18 = _S3.granularity;
    return TextureFootprintx3C2x3E_0(_TextureFootprintDatax3C2x3E_0(f_14, f_15, f_16, f_17, f_18), f_13);
}

TextureFootprintx3C2x3E_0 queryFootprintFineGradClamp_0(uint granularity_3, vec2 coords_3, vec2 dx_0, vec2 dy_0, float lodClamp_0)
{
    gl_TextureFootprint2DNV _S4;
    bool f_19 = textureFootprintGradClampNV(sampler2D(colors_0, s_0), coords_3, dx_0, dy_0, lodClamp_0, int(granularity_3), false, _S4);
    uvec2 f_20 = _S4.anchor;
    uvec2 f_21 = _S4.offset;
    uvec2 f_22 = _S4.mask;
    uint f_23 = _S4.lod;
    uint f_24 = _S4.granularity;
    return TextureFootprintx3C2x3E_0(_TextureFootprintDatax3C2x3E_0(f_20, f_21, f_22, f_23, f_24), f_19);
}

TextureFootprintx3C3x3E_0 queryFootprintFine_0(uint granularity_4, vec3 coords_4)
{
    gl_TextureFootprint3DNV _S5;
    bool f_25 = textureFootprintNV(sampler3D(volume_0, s_0), coords_4, int(granularity_4), false, _S5);
    uvec3 f_26 = _S5.anchor;
    uvec3 f_27 = _S5.offset;
    uvec2 f_28 = _S5.mask;
    uint f_29 = _S5.lod;
    uint f_30 = _S5.granularity;
    return TextureFootprintx3C3x3E_0(_TextureFootprintDatax3C3x3E_0(f_26, f_27, f_28, f_29, f_30), f_25);
}

uvec3 get_6(_TextureFootprintDatax3C3x3E_0 this_6)
{
    return this_6._anchor_1;
}

void main()
{
    uint r_0 = mix_0(queryFootprintCoarse_0(size_0, uv_0.xy)) ^ mix_0(queryFootprintFineBias_0(size_0, uv_0.xy, 1.0)) ^ mix_0(queryFootprintCoarseLevel_0(size_0, uv_0.xy, 2.0)) ^ mix_0(queryFootprintFineGradClamp_0(size_0, uv_0.xy, dFdx(uv_0.xy), dFdy(uv_0.xy), 0.5));
    result_0._data[0] = r_0 ^ get_6(queryFootprintFine_0(size_0, uv_0).x24base_1).z;
}
