// targets: spirv glsl
// The values do not fit to the instruction that a function is.

[[vk::spirv_instruction(12, "GLSL.std.450")]]
T to_degrees<T>(T a);

[[vk::spirv_instruction(129)]]
float sum(float a, float2 b);

[[vk::spirv_instruction(81)]]
float part(float2 a, int at);

[[vk::spirv_instruction(234)]]
uint count(inout uint at, uint scope, uint order, uint n);

[[vk::spirv_instruction(87)]]
float4 read(Texture2D<float4> image, float2 at);

[[vk::spirv_instruction(252)]]
void stop();

[[vk::spirv_instruction(146)]]
int2 wide(int a, int b);

Texture2D<float4> image;

[shader("fragment")]
float4 pixel(float2 uv : TEXCOORD0, nointerpolation int at : AT) : SV_Target
{
    float4 r = float4(uv, 0, 0);
    r.x += to_degrees(at);
    r.y += (float)to_degrees((double)uv.x);
    r.z += sum(uv.x, uv);
    r.w += part(uv, at);
    uint n = 0;
    r.x += count(n, 1, 0, 2);
    r += read(image, uv);
    if (uv.x > 1)
        stop();
    return r;
}
