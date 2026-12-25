// The host asks for buffers that can be used by their own names, so these names need to be different from others.
struct Light
{
    float4 color;
}

cbuffer Light
{
    float4 direction;
}

cbuffer shade
{
    float4 shade;
    float4 tint;
}

cbuffer Camera
{
    float4x4 view;
}

cbuffer Camera
{
    float4x4 projection;
}

float4 lit(float4 v)
{
    return mul(Camera.view, v) * shade * tint;
}
