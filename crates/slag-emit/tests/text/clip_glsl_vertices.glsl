#version 450

in gl_PerVertex
{
    float gl_ClipDistance[3];
    vec4 gl_Position;
} gl_in[];

layout(triangles) in;
layout(max_vertices = 1) out;
layout(triangle_strip) out;

out float gl_ClipDistance[3];

void main()
{
    gl_Position = gl_in[1].gl_Position;
    gl_ClipDistance[0] = gl_in[2].gl_ClipDistance[1];
    EmitVertex();
}
