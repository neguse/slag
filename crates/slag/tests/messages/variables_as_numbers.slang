// targets: spirv
// The address of a variable is no number on a GPU. What is asked about it here has an answer without one, except for its halves.
groupshared uint shared_count;
RWStructuredBuffer<uint> result;

typealias SharedPtr = Ptr<uint, Access.ReadWrite, AddressSpace.GroupShared>;

[shader("compute")]
[numthreads(1, 1, 1)]
void has_answers()
{
    SharedPtr p = __getAddress(shared_count);
    SharedPtr q = p;
    result[0] = bool(p) ? 1 : 0;
    result[1] = p == q ? 1 : 0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void in_halves()
{
    SharedPtr p = __getAddress(shared_count);
    result[2] = bit_cast<uint2>(p).y;
}
