// targets: spirv metal glsl
// What stands behind the last field of a struct in the memory of the device. The host knows how many elements there are.
struct Vertex { float3 place; float2 uv; };
struct Mesh
{
    float4x4 turn;
    uint count;
    Vertex vertices[];
};

struct Scene
{
    Mesh* mesh;
    float3* places;
};
[[vk::push_constant]] Scene scene;

[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= scene.mesh.count)
        return;
    let v = scene.mesh.vertices[id.x];
    scene.places[id.x] = mul(scene.mesh.turn, float4(v.place, 1.0)).xyz + scene.mesh.vertices[0].uv.x;
    scene.mesh.vertices[id.x].uv.y = 0.0;
}
