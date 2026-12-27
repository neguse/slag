#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_debug_printf : require
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_EXT_shader_explicit_arithmetic_types_int16 : require

layout(std430, binding = 1) buffer StructuredBuffer_int64_t_t_0
{
    int64_t _data[];
} large_0;

layout(std430, binding = 2) buffer StructuredBuffer_u64vec2_t_0
{
    u64vec2 _data[];
} pairs_0;

struct GlobalParams_0
{
    int kind_0;
    vec2 at_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    int kind_0;
    vec2 at_0;
} globalParams_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    debugPrintfEXT("start\n");
    debugPrintfEXT("%d %u %x %c, 100%%", globalParams_0.kind_0, globalParams_0.kind_0 == 1, 1, globalParams_0.kind_0);
    int16_t _S1 = int16_t(globalParams_0.kind_0);
    debugPrintfEXT("%5.2f %e|%-8d|%d", globalParams_0.at_0.x, float16_t(globalParams_0.at_0.y), globalParams_0.kind_0, _S1);
    debugPrintfEXT("%ld %ld %ld %lx", large_0._data[0], large_0._data[1], large_0._data[2], large_0._data[3]);
    debugPrintfEXT("%v2lu %v2lu", pairs_0._data[0], pairs_0._data[1]);
    debugPrintfEXT("%v3u %v3d %v2f %1.3v2f", gl_GlobalInvocationID, gl_GlobalInvocationID, globalParams_0.at_0, f16vec2(globalParams_0.at_0));
    debugPrintfEXT("%v2d %v2x", greaterThan(globalParams_0.at_0, vec2(1.0)), ivec2(globalParams_0.kind_0));
    debugPrintfEXT("%v2d %v2x", i16vec2(_S1), i16vec2(_S1));
    debugPrintfEXT("%d %f", globalParams_0.kind_0, globalParams_0.at_0.x);
    debugPrintfEXT("kind is %d\n", globalParams_0.kind_0);
    debugPrintfEXT("100%% is %d\n", int(uint(globalParams_0.kind_0) + 1U));
    debugPrintfEXT("same");
}
