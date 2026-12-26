#version 450

layout(quads, equal_spacing) in;

layout(location = 0)
in uint points_number_0[];

flat layout(location = 0)
out uint entryPointParam_domain_number_0;

void main()
{
    gl_Position = mix(gl_in[0].gl_Position, gl_in[3].gl_Position, vec4(gl_TessCoord.x * gl_TessCoord.y)) + gl_TessCoord.z;
    entryPointParam_domain_number_0 = points_number_0[1];
}

#version 450

flat layout(location = 0)
in uint p_number_0;

flat layout(location = 1)
in ivec2 signed_0;

flat layout(location = 2)
in uint far_0;

layout(location = 0)
out vec4 entryPointParam_fragment_0;

void main()
{
    entryPointParam_fragment_0 = vec4(p_number_0 + uvec4(signed_0.xyxy) + far_0);
}
