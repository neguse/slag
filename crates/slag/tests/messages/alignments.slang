// targets: spirv
RWByteAddressBuffer bytes;

[shader("compute")] [numthreads(1, 1, 1)]
void copies()
{
    int2 pair = bytes.LoadAligned<int2>(0, 6);
    bytes.Store<int2>(8, pair, 12);
}
