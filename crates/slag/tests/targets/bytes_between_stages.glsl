#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int8 : require
#extension GL_EXT_shader_8bit_storage : require

layout(location = 0)
in ivec2 at_0;

layout(location = 1)
in uvec3 parts_0;

flat layout(location = 0)
out int entryPointParam_place_depth_0;

flat layout(location = 1)
out uvec3 entryPointParam_place_parts_0[2];

void main()
{
    i8vec2 at_1 = i8vec2(at_0);
    u8vec3 parts_1 = u8vec3(parts_0);
    int _S1 = int(at_1.x);
    uint _S2 = uint(parts_1.x);
    uint _S3 = uint(parts_1.y);
    uint _S4 = uint(parts_1.z);
    uvec3 _S5[2] = uvec3[2](uvec3(_S2, _S3, _S4), uvec3(_S4, _S3, _S2));
    gl_Position = vec4(float(at_1.x), float(at_1.y), 0.0, 1.0);
    entryPointParam_place_depth_0 = _S1;
    entryPointParam_place_parts_0 = _S5;
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int8 : require
#extension GL_EXT_shader_8bit_storage : require

flat layout(location = 0)
in int p_depth_0;

flat layout(location = 1)
in uvec3 p_parts_0[2];

layout(location = 0)
out int entryPointParam_paint_depth_0;

layout(location = 1)
out uvec3 entryPointParam_paint_parts_0;

void main()
{
    uvec3 _S1 = p_parts_0[1U];
    uvec3 _S2 = uvec3(u8vec3(uint8_t(_S1.x), uint8_t(_S1.y), uint8_t(_S1.z)));
    entryPointParam_paint_depth_0 = int(int8_t(p_depth_0));
    entryPointParam_paint_parts_0 = _S2;
}
