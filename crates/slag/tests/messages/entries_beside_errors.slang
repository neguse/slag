// The entry points are checked although other declarations are wrong, and nothing that is unknown there is reported again.
struct Rec { Rec inner; }
struct Input { Unknown a : COLOR; float4 place : SV_Position; }
int helper() { return missing; }

[shader("vertex")]
Atomic<int> a() : COUNT { return {}; }

[shader("compute")] [numthreads(1, 1, 1)]
void b(float3 id : SV_DispatchThreadID) { }

[shader("vertex")]
float4 c(Input input, Unknown x : SV_VertexID) : SV_Position { return 0; }

[shader("compute")] [numthreads(1, MISSING, 1)]
void d(uint3 id : SV_DispatchThreadID) { }

[shader("vertex")]
Rec e(Rec rec) { return rec; }
