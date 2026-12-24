// targets: spirv
struct Colors
{
    [[vk::location(0)]] float4 first : SV_Target0;
    float4 second : SV_Target1;
}
[shader("fragment")]
Colors partly() { return {}; }
