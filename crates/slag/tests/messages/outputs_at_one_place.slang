// targets: spirv
[[vk::location(0)]] out float4 color;

[shader("fragment")]
float4 meeting() : SV_Target0
{
    color = 1;
    return 0;
}
