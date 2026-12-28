cbuffer View : register(b2) { float4x4 view; }
cbuffer Scene : register(b1) { float4 tint; }

[shader("fragment")]
float4 paint() : SV_Target { return view[0] + tint; }
