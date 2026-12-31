struct Corner_0
{
    float4 position_0 : SV_Position;
};

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void build(out vertices Corner_0 corners_0[3L], out indices uint3 triangles_0[1L])
{
    SetMeshOutputCounts(3U, 1U);
    triangles_0[0U] = uint3(0U, 1U, 2U);
    int k_0 = int(0);
    for(;;)
    {
        if(!(k_0 < 3L))
        {
            break;
        }
        float _S1 = float(k_0);
        Corner_0 _S2 = { float4(_S1, _S1, 0.0f, 1.0f) };
        corners_0[uint(k_0)] = _S2;
        k_0 = k_0 + 1L;
    }
}
