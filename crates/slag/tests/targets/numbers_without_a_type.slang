// targets: metal wgsl
// The bytes of a constant are known, also where the target cannot calculate with its type.
RWByteAddressBuffer result;
static const uint64_t mark = 0x0123456789abcdefULL;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    result.Store<uint64_t>(id.x, mark);
    result.Store<uint64_t>(id.y, 0);
    result.Store<double>(id.z, -0.5L);
}
