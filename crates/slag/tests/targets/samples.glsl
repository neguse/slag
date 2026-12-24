#version 450

layout(location = 0)
out vec4 entryPointParam_resolve_0;

layout(input_attachment_index = 1)
layout(binding = 0)
uniform subpassInputMS flows_0;

void main()
{
    entryPointParam_resolve_0 = subpassLoad(flows_0, int(int(uint(gl_SampleID)))).xy.xyxy;
}
