// targets: spirv metal
// Vulkan has only bytes behind a pointer. On Metal the numbers of the resources lie there, so all of this is allowed.
struct Scene { Texture2D<float> picture; uint count; }
struct Node { Node* next; Scene scene; }
struct Holder { Node* first; uint count; }

uniform Scene* scene;
uniform uint64_t address;
StructuredBuffer<Holder> holders;
Scene* unused;
RWStructuredBuffer<uint> result;

[shader("compute")] [numthreads(1, 1, 1)]
void data() { result[0] = scene->count; }

[shader("compute")] [numthreads(1, 1, 1)]
void texture() { result[0] = uint(scene->picture.Load(int3(0))); }

[shader("compute")] [numthreads(1, 1, 1)]
void made() { result[0] = ((Scene*)address)->count; }

[shader("compute")] [numthreads(1, 1, 1)]
void held() { result[0] = holders[0].count; }

[shader("compute")] [numthreads(1, 1, 1)]
void good() { result[0] = 1; }
