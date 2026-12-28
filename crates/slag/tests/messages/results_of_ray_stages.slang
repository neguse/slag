// targets: hlsl spirv
struct Payload { float4 color; }

[shader("miss")]
float4 sky(inout Payload p) { p.color = 1; return p.color; }

[shader("callable")]
Payload call(inout Payload p) { p.color = 1; return p; }
