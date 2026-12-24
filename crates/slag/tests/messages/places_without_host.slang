// The host binds nothing to a value that a stage before or the hardware gives.
float4 tint;

[shader("fragment")]
float4 a([[vk::binding(1)]] float2 uv : TEXCOORD, float4 color : COLOR : register(t0)) : SV_Target { return color * uv.x; }
