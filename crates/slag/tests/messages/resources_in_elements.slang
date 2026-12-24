// Bytes are all that a structured buffer has, and only the buffers that a shader uses matter to it.
struct Item { Texture2D picture; float weight; }
struct Scene { StructuredBuffer<Item> items; Texture2D good; }
ParameterBlock<Scene> scene;
StructuredBuffer<Item> all;
StructuredBuffer<Item> unused;
RWStructuredBuffer<float> result;

[shader("compute")] [numthreads(1, 1, 1)]
void a() { result[0] = all[0].weight; }

[shader("compute")] [numthreads(1, 1, 1)]
void b() { result[0] = scene.good.Load(int3(0)).x; }
