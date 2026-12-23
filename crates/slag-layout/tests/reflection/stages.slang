struct VertexIn { float3 position : POSITION; float2 uv[2] : TEXCOORD; }
struct Varyings { float4 position : SV_Position; float3x2 frame : FRAME; nointerpolation uint id : ID; }
struct Located { [[vk::location(3)]] float4 a : A; [[vk::location(1)]] float2 b : B; }
struct Targets { float4 color : SV_Target0; float4 bright : SV_Target1; float depth : SV_Depth; }
[shader("vertex")] Varyings vertexMain(VertexIn input, uint index : SV_VertexID, uniform float4x4 camera) { Varyings r = {}; return r; }
[shader("fragment")] Targets fragmentMain(Varyings input, bool front : SV_IsFrontFace) { Targets r = {}; return r; }
[shader("fragment")] float4 locatedMain(Located input, sample float w : W) : SV_Target2 { return 0; }
