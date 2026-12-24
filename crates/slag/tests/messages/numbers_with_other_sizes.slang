// The number 0 in the place of an instruction gives the same bits another type, so there have to be as many.
__intrinsic_type(UInt)
struct Id
{
    __init(uint value) { this = __slang_noop_cast<Id>(value); }
    __intrinsic_op(0) uint64_t wide();
    __intrinsic_op(0) bool isSet();
    __intrinsic_op(0) float asFloat();
}

RWStructuredBuffer<uint64_t> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill()
{
    Id id = Id(3);
    results[0] = id.wide() + uint64_t(id.isSet()) + uint64_t(id.asFloat());
}
