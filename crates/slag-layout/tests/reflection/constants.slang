enum Filter { Box, Tent }
struct Params { float4 tint; int count; }
[[vk::constant_id(1)]] const int width = 8;
[SpecializationConstant] const float scale = 1.5;
ConstantBuffer<Params> params;
[SpecializationConstant] const bool is_dark;
[[vk::constant_id(4)]] const Filter filter = Filter.Tent;
RWStructuredBuffer<float> result;
[shader("compute")] [numthreads(4, width, 1)] void main(uint3 id : SV_DispatchThreadID) { result[id.x] = is_dark ? 0 : params.tint.x * scale; }
