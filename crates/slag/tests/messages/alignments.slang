// targets: spirv
RWByteAddressBuffer bytes;

[shader("compute")] [numthreads(1, 1, 1)]
void copies()
{
    int2 pair = bytes.LoadAligned<int2>(0, 6);
    bytes.Store<int2>(8, pair, 12);
}
[shader("compute")] [numthreads(1, 1, 1)]
void does_not_fit()
{
    int4 four = bytes.LoadAligned<int4>(20, 16);
    bytes.Store<int64_t>(8, four.x, 4);
    // Upstream takes these, and nobody promises anything with a zero.
    four = bytes.LoadAligned<int4>(20, 0);
    bytes.Store<int4>(32, four, 16);
}
