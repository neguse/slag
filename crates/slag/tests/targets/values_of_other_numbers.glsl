#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require

layout(location = 0)
in vec4 at_0;

out float gl_ClipDistance[3];

void main()
{
    float _S1 = float(double(at_0.x));
    float _S2 = float(float16_t(at_0.y));
    float _S3 = float(float16_t(at_0.z));
    gl_Position = at_0;
    gl_ClipDistance[0] = _S1;
    gl_ClipDistance[1] = _S2;
    gl_ClipDistance[2] = _S3;
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require

in gl_PerVertex
{
    float gl_ClipDistance[3];
    vec4 gl_Position;
} gl_in[];

layout(triangles) in;
layout(max_vertices = 1) out;
layout(points) out;

out float gl_ClipDistance[3];

void main()
{
    float _S1 = float(double(ivec3(vec3(gl_in[1].gl_ClipDistance[0], gl_in[1].gl_ClipDistance[1], gl_in[1].gl_ClipDistance[2])).x));
    float _S2 = float(float16_t(ivec3(vec3(gl_in[2].gl_ClipDistance[0], gl_in[2].gl_ClipDistance[1], gl_in[2].gl_ClipDistance[2])).y));
    float _S3 = float(float16_t(ivec3(vec3(gl_in[2].gl_ClipDistance[0], gl_in[2].gl_ClipDistance[1], gl_in[2].gl_ClipDistance[2])).z));
    gl_Position = vec4(ivec4(gl_in[0].gl_Position));
    gl_ClipDistance[0] = _S1;
    gl_ClipDistance[1] = _S2;
    gl_ClipDistance[2] = _S3;
    EmitVertex();
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require

in gl_PerVertex
{
    float gl_ClipDistance[3];
    vec4 gl_Position;
} gl_in[];

layout(quads, equal_spacing) in;

out float gl_ClipDistance[3];

void main()
{
    dvec2 at_0 = dvec2(gl_TessCoord.xy);
    float _S1 = float(at_0.x + at_0.y * double(gl_in[1].gl_ClipDistance[0]));
    float _S2 = float(float16_t(gl_in[0].gl_ClipDistance[1]));
    float _S3 = float(float16_t(gl_in[0].gl_ClipDistance[2]));
    gl_Position = gl_in[0].gl_Position;
    gl_ClipDistance[0] = _S1;
    gl_ClipDistance[1] = _S2;
    gl_ClipDistance[2] = _S3;
}
