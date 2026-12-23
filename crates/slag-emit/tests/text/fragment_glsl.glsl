#version 450

layout(binding = 0, set = 1) uniform texture2D albedo_0;

layout(binding = 1, set = 2) uniform sampler linear_0;

layout(location = 0) in vec2 uv_0;

layout(location = 1) noperspective centroid in float light_0;

layout(location = 2) flat in uint id_0;

layout(location = 0) out vec4 color_0;

layout(location = 1) out vec2 glow_0;

void main()
{
    vec4 _S1 = texture(sampler2D(albedo_0, linear_0), uv_0);
    vec4 _S2 = _S1 * light_0;
    color_0 = gl_FrontFacing ? _S2 : _S1;
    glow_0 = vec2(float(id_0));
    gl_FragDepth = gl_FragCoord.z;
    if(_S1.w < 0.5)
    {
        discard;
    }
}
