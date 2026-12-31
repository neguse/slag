// targets: metal
struct Material { Texture2D<float4> picture; uint count; }
uniform Texture2D<float4> picture;
uniform Material material;
uniform Texture2D<float4>* place;
uniform Material* materials;

[shader("compute")] [numthreads(1, 1, 1)]
void one() { *place = picture; }

[shader("compute")] [numthreads(1, 1, 1)]
void whole() { materials[1] = material; }

// Nothing says where this is, but it is memory in any case.
[shader("compute")] [numthreads(1, 1, 1)]
void nowhere() { Texture2D<float4>* p; *p = picture; }
