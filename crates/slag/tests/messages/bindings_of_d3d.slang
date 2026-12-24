// targets: hlsl
Texture2D twice : register(t0) : register(t1);

[shader("fragment")]
float4 shade() : SV_Target { return twice.Load(int3(0)); }
