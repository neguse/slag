// targets: metal
// Code of the target makes a buffer from an address, and the shader reads from it what it needs.
__target_intrinsic(metal, "reinterpret_cast<$TR>($0)")
ConstantBuffer<T> bufferAt<T>(uint64_t address);
__target_intrinsic(metal, "reinterpret_cast<$TR>($0)")
RWStructuredBuffer<T> listAt<T>(uint64_t address);

struct Scene
{
    bool isLit;
    float3x3 turn;
    float3 corners[8];
}
uniform uint64_t scene;
uniform uint64_t points;

[shader("compute")] [numthreads(1, 1, 1)]
void move(uint3 id : SV_DispatchThreadID)
{
    let data = bufferAt<Scene>(scene);
    let list = listAt<float3>(points);
    if (data.isLit)
        list[id.x] = mul(data.turn, list[id.x] + data.corners[id.y]);
}
