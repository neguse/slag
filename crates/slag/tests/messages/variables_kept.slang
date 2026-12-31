// targets: spirv
groupshared uint shared_count;

typealias SharedPtr = Ptr<uint, Access.ReadWrite, AddressSpace.GroupShared>;
struct Entry
{
    SharedPtr counter;
    uint number;
}
RWStructuredBuffer<Entry> entries;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    entries[id.x].counter = __getAddress(shared_count);
}
