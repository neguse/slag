// targets: spirv
// Words that choose where a parameter is bound, and contradict each other or do not fit.
struct Data { float4 color; }

[[vk::shader_record]] ConstantBuffer<Data> record;
[[vk::shader_record]] ConstantBuffer<Data> second_record;
[[vk::location(1)]] Texture2D located;
Sampler2D both : register(t2);

[shader("fragment")]
float4 shade([[vk::index(1)]] float4 other : TEXCOORD) : SV_Target
{
    return record.color + second_record.color + located.Load(int3(0)) + both.Sample(0.5) + other;
}
