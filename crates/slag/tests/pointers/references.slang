// targets: spirv glsl
// Pointers in all the places where GLSL has to write them as references to blocks.

struct Node
{
    float value;
    Node* next;
    float3 position;
    bool is_leaf;
    int many[4];
}

struct Mesh
{
    int count;
    float3 points[];
}

struct Roots
{
    Node* first;
    float3* points;
    int** deep;
    Mesh* mesh;
    Ptr<float3[2][]> pairs;
}

ConstantBuffer<Roots> roots;
uniform Node* extra;
RWStructuredBuffer<int*> list;
RWByteAddressBuffer raw;
RWStructuredBuffer<float> result;
groupshared int* shared_pointer;

float sum(Node* from)
{
    float s = 0;
    for (Node* n = from; n != nullptr; n = n->next)
        s += n->is_leaf ? n->value : 0;
    return s;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID, uint index : SV_GroupIndex)
{
    int* numbers = *roots.deep;
    if (index == 0)
        shared_pointer = numbers + 1;
    GroupMemoryBarrierWithGroupSync();
    InterlockedAdd(shared_pointer[2], 1);
    list[id.x] = shared_pointer;
    raw.Store(8, raw.Load<int*>(0) + 1);
    roots.points[id.x].y = 2;
    Node copy = *extra;
    copy.next = nullptr;
    extra[1] = copy;
    result[0] = sum(roots.first) + extra->many[id.y];
    result[1] = roots.mesh->points[id.y].z + roots.mesh[1].count;
    result[2] = (*roots.pairs)[id.z][1].x;
    result[3] = *(float*)numbers;
    result[4] = uint64_t(numbers) < uint64_t(shared_pointer) ? 1 : 0;
}
