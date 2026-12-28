// targets: metal spirv
// On Metal a handle is what the host writes into an argument buffer, which takes eight bytes at a multiple of eight.
struct Data { float x; };
RWStructuredBuffer<uint2> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    result[0] = uint2(sizeof(Texture2D<float4>.Handle), alignof(Texture2D<float4>.Handle));
    result[1] = uint2(sizeof(SamplerState.Handle), alignof(SamplerState.Handle));
    result[2] = uint2(sizeof(ConstantBuffer<Data>.Handle), alignof(ConstantBuffer<Data>.Handle));
    result[3] = uint2(sizeof(StructuredBuffer<Data>.Handle), alignof(StructuredBuffer<Data>.Handle));
    result[4] = uint2(sizeof(RaytracingAccelerationStructure.Handle), alignof(RaytracingAccelerationStructure.Handle));
}
