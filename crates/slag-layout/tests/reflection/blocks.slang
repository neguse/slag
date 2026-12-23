struct Entry { float3 color; float weight; }
cbuffer Frame { float4x4 view; float time; }
cbuffer Light : register(b3) { float3 direction; float power; } light;
tbuffer Table { float4 rows[4]; int count; }
TextureBuffer<Entry> entry;
TextureBuffer<Entry> entries[2];
cbuffer Shadow { float bias; Texture2D<float> depths; }
RWStructuredBuffer<float4> result;
[shader("compute")] [numthreads(1, 1, 1)] void main() { }
