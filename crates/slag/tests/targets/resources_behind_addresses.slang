// targets: spirv metal
// The address is only the way to a variable of the shader, and nothing is written into a buffer.
Texture2D<float4> image;
RWStructuredBuffer<float4> result;
static Texture2D<float4> kept;

[noinline] void keep() { *__getAddress(kept) = image; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    keep();
    result[0] = kept.Load(int3(id));
}
