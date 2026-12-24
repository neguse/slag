#version 450
#extension GL_NV_shader_texture_footprint : require
#extension GL_ARB_sparse_texture_clamp : require

layout(location = 0)
in vec3 uv_0;

flat layout(location = 1)
in uint size_0;

layout(binding = 0)
uniform texture2D colors_0;

layout(binding = 1)
uniform texture3D volume_0;

layout(binding = 2)
uniform sampler s_0;

layout(std430, binding = 3) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

struct _TextureFootprintData_0
{
    uvec2 _anchor_0;
    uvec2 _offset_0;
    uvec2 _mask_0;
    uint _lod_0;
    uint _granularity_0;
};

struct TextureFootprint_0
{
    _TextureFootprintData_0 x24base_0;
    bool _isSingleLevel_0;
};

uint mix_0(TextureFootprint_0 f_0)
{
    return f_0.x24base_0._anchor_0.x ^ f_0.x24base_0._offset_0.y ^ f_0.x24base_0._mask_0.x ^ f_0.x24base_0._lod_0 ^ f_0.x24base_0._granularity_0 ^ uint(f_0._isSingleLevel_0);
}

void main()
{
    gl_TextureFootprint2DNV _S1;
    bool f_1 = textureFootprintNV(sampler2D(colors_0, s_0), uv_0.xy, int(size_0), true, _S1);
    uvec2 f_2 = _S1.anchor;
    uvec2 f_3 = _S1.offset;
    uvec2 f_4 = _S1.mask;
    uint f_5 = _S1.lod;
    uint f_6 = _S1.granularity;
    gl_TextureFootprint2DNV _S2;
    bool f_7 = textureFootprintNV(sampler2D(colors_0, s_0), uv_0.xy, int(size_0), false, _S2, 1.0);
    uvec2 f_8 = _S2.anchor;
    uvec2 f_9 = _S2.offset;
    uvec2 f_10 = _S2.mask;
    uint f_11 = _S2.lod;
    uint f_12 = _S2.granularity;
    gl_TextureFootprint2DNV _S3;
    bool f_13 = textureFootprintLodNV(sampler2D(colors_0, s_0), uv_0.xy, 2.0, int(size_0), true, _S3);
    uvec2 f_14 = _S3.anchor;
    uvec2 f_15 = _S3.offset;
    uvec2 f_16 = _S3.mask;
    uint f_17 = _S3.lod;
    uint f_18 = _S3.granularity;
    uint r_0 = mix_0(TextureFootprint_0(_TextureFootprintData_0(f_2, f_3, f_4, f_5, f_6), f_1)) ^ mix_0(TextureFootprint_0(_TextureFootprintData_0(f_8, f_9, f_10, f_11, f_12), f_7)) ^ mix_0(TextureFootprint_0(_TextureFootprintData_0(f_14, f_15, f_16, f_17, f_18), f_13));
    gl_TextureFootprint2DNV _S4;
    bool f_19 = textureFootprintGradClampNV(sampler2D(colors_0, s_0), uv_0.xy, dFdx(uv_0.xy), dFdy(uv_0.xy), 0.5, int(size_0), false, _S4);
    uvec2 f_20 = _S4.anchor;
    uvec2 f_21 = _S4.offset;
    uvec2 f_22 = _S4.mask;
    uint f_23 = _S4.lod;
    uint f_24 = _S4.granularity;
    gl_TextureFootprint3DNV _S5;
    bool f_25 = textureFootprintNV(sampler3D(volume_0, s_0), uv_0, int(size_0), false, _S5);
    uvec3 f_26 = _S5.anchor;
    result_0._data[0] = r_0 ^ mix_0(TextureFootprint_0(_TextureFootprintData_0(f_20, f_21, f_22, f_23, f_24), f_19)) ^ f_26.z;
}
