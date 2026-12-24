// targets: metal
// Without a length nobody can write the type of this parameter in MSL.
Texture2D<float4> textures[];
RWStructuredBuffer<float4> output;

[noinline] float4 load(Texture2D<float4> list[], uint k) { return list[k].Load(int3(0)); }

[shader("compute")] [numthreads(1, 1, 1)]
void loads(uint3 id : SV_DispatchThreadID) { output[0] = load(textures, id.x); }
