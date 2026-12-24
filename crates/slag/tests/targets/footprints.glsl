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
    bool _S2 = textureFootprintNV(sampler2D(colors_0, s_0), uv_0.xy, int(size_0), true, _S1);
    uvec2 _S3 = _S1.anchor;
    uvec2 _S4 = _S1.offset;
    uvec2 _S5 = _S1.mask;
    uint _S6 = _S1.lod;
    uint _S7 = _S1.granularity;
    gl_TextureFootprint2DNV _S8;
    bool _S9 = textureFootprintNV(sampler2D(colors_0, s_0), uv_0.xy, int(size_0), false, _S8, 1.0);
    uvec2 _S10 = _S8.anchor;
    uvec2 _S11 = _S8.offset;
    uvec2 _S12 = _S8.mask;
    uint _S13 = _S8.lod;
    uint _S14 = _S8.granularity;
    gl_TextureFootprint2DNV _S15;
    bool _S16 = textureFootprintLodNV(sampler2D(colors_0, s_0), uv_0.xy, 2.0, int(size_0), true, _S15);
    uvec2 _S17 = _S15.anchor;
    uvec2 _S18 = _S15.offset;
    uvec2 _S19 = _S15.mask;
    uint _S20 = _S15.lod;
    uint _S21 = _S15.granularity;
    uint r_0 = mix_0(TextureFootprint_0(_TextureFootprintData_0(_S3, _S4, _S5, _S6, _S7), _S2)) ^ mix_0(TextureFootprint_0(_TextureFootprintData_0(_S10, _S11, _S12, _S13, _S14), _S9)) ^ mix_0(TextureFootprint_0(_TextureFootprintData_0(_S17, _S18, _S19, _S20, _S21), _S16));
    gl_TextureFootprint2DNV _S22;
    bool _S23 = textureFootprintGradClampNV(sampler2D(colors_0, s_0), uv_0.xy, dFdx(uv_0.xy), dFdy(uv_0.xy), 0.5, int(size_0), false, _S22);
    uvec2 _S24 = _S22.anchor;
    uvec2 _S25 = _S22.offset;
    uvec2 _S26 = _S22.mask;
    uint _S27 = _S22.lod;
    uint _S28 = _S22.granularity;
    gl_TextureFootprint3DNV _S29;
    bool _S30 = textureFootprintNV(sampler3D(volume_0, s_0), uv_0, int(size_0), false, _S29);
    uvec3 _S31 = _S29.anchor;
    result_0._data[0] = r_0 ^ mix_0(TextureFootprint_0(_TextureFootprintData_0(_S24, _S25, _S26, _S27, _S28), _S23)) ^ _S31.z;
}
