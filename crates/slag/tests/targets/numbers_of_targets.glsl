#version 450

layout(location = 0)
in vec4 at_0;

layout(location = 0)
out uvec2 entryPointParam_paint_flags_0;

layout(location = 1)
out vec2 entryPointParam_paint_rows_0_0;

layout(location = 2)
out vec2 entryPointParam_paint_rows_1_0;

layout(location = 3)
out uint entryPointParam_paint_count_0;

void main()
{
    vec2 _S1 = at_0.xy;
    vec2 _S2 = at_0.zw;
    uint _S3 = uint(at_0.x);
    entryPointParam_paint_flags_0 = uvec2(greaterThan(at_0.xy, vec2(0.0)));
    entryPointParam_paint_rows_0_0 = _S1;
    entryPointParam_paint_rows_1_0 = _S2;
    entryPointParam_paint_count_0 = _S3;
}
