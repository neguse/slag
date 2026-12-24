#version 450

layout(location = 0)
in vec2 uv_0;

layout(location = 0)
out vec4 entryPointParam_blur_0;

layout(binding = 0)
uniform texture2D image_0;

layout(binding = 1)
uniform sampler taps_0;

void main()
{
    entryPointParam_blur_0 = 0.0 + textureLodOffset(sampler2D(image_0, taps_0), uv_0, 0.0, ivec2(-1, 0)) * 0.25 + textureLodOffset(sampler2D(image_0, taps_0), uv_0, 0.0, ivec2(0)) * 0.5 + textureLodOffset(sampler2D(image_0, taps_0), uv_0, 0.0, ivec2(1, 0)) * 0.25;
}

#version 450

layout(location = 0)
in vec2 uv_0;

flat layout(location = 1)
in int key_0;

layout(location = 0)
out vec4 entryPointParam_find_0;

layout(binding = 0)
uniform texture2D image_0;

layout(binding = 1)
uniform sampler taps_0;

layout(std430, binding = 2) readonly buffer StructuredBuffer_int_t_0
{
    int _data[];
} keys_0;

void main()
{
    int found_0;
    if(keys_0._data[0] == key_0)
    {
        found_0 = 0;
    }
    else
    {
        if(keys_0._data[1] == key_0)
        {
            found_0 = 1;
        }
        else
        {
            if(keys_0._data[2] == key_0)
            {
                found_0 = 2;
            }
            else
            {
                found_0 = -1;
            }
        }
    }
    entryPointParam_find_0 = (0.0 + textureLodOffset(sampler2D(image_0, taps_0), uv_0, 1.0, ivec2(0, 1)) + textureLodOffset(sampler2D(image_0, taps_0), uv_0, 2.0, ivec2(0, 2)) + textureLodOffset(sampler2D(image_0, taps_0), uv_0, 2.0, ivec2(1, 2))) * float(found_0);
}
