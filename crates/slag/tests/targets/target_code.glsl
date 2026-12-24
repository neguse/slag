#version 460
#extension GL_EXT_control_flow_attributes : require
// Before all code.

layout(location = 0)
in vec2 at_0;

flat layout(location = 1)
in ivec2 k_0;

layout(location = 0)
out vec4 entryPointParam_pixel_0;

layout(binding = 0)
uniform texture2D image_0;

layout(binding = 1)
uniform sampler2D pair_0;

layout(binding = 2)
uniform sampler smooth_sampler_0;

float one_of_0(float x_0)
{
    return x_0 + 1.0;
}

float special_0(float x_1)
{
    return x_1 * 2.0;
}

float with_needs_0(float x_2)
{
    return x_2 - 1.0;
}

void main()
{
    float whole_0;
    modf((at_0.x * 7.0), (whole_0));
    ivec2 n_0 = (ivec2((k_0.x), (3)));
    float a_0 = at_0.y;
    float b_0 = max(at_0.x, 0.5);
    vec2 f_0 = (vec2((a_0), (b_0)));
    vec4 _S1 = (textureLod(sampler2D(image_0, smooth_sampler_0), (at_0), 0));
    vec4 _S2 = (textureLod((pair_0), (at_0), 0));
    vec4 c_0 = _S1 + _S2;
    float _S3 = (((whole_0) * 4.0));
    vec4 _S4 = c_0 * _S3 + vec4(f_0, vec2(n_0)) + one_of_0(at_0.x) * special_0(at_0.y);
    float _S5 = with_needs_0(at_0.x);
    vec4 _S6 = _S4 + _S5;
    float _S7 = (((at_0.y) + 2));
    entryPointParam_pixel_0 = _S6 + _S7;
}
