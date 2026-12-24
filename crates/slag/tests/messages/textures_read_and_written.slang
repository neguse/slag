// targets: metal
// MSL has a limit for textures that a shader reads and writes. Those that it only writes do not count.
RWTexture2D<float> changed[8];
RWTexture2D<float> last;
RWTexture2D<float> written;

[shader("compute")] [numthreads(1, 1, 1)]
void good(uint3 at : SV_DispatchThreadID)
{
    changed[at.z][at.xy] += 1;
    written[at.xy] = 1;
}

[shader("compute")] [numthreads(1, 1, 1)]
void bad(uint3 at : SV_DispatchThreadID)
{
    changed[at.z][at.xy] += 1;
    last[at.xy] += 1;
}
