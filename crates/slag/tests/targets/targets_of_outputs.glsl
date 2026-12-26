#version 450

layout(location = 0)
in vec2 at_0;

layout(location = 1)
out vec4 entryPointParam_fragment_first_0;

layout(location = 0)
out vec4 entryPointParam_fragment_chosen_0;

layout(location = 3)
out vec4 entryPointParam_fragment_last_0[2];

layout(location = 2)
out vec4 entryPointParam_fragment_other_0;

void main()
{
    vec4 _S1 = at_0.yxyx;
    vec4 _S2[2] = vec4[2](at_0.xxyy, at_0.yyxx);
    vec4 _S3 = at_0.yxxy;
    entryPointParam_fragment_first_0 = at_0.xyxy;
    entryPointParam_fragment_chosen_0 = _S1;
    entryPointParam_fragment_last_0 = _S2;
    entryPointParam_fragment_other_0 = _S3;
}
