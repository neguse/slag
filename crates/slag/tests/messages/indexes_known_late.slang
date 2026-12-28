// Indexes that are constants only after variables and loops are gone.
RWStructuredBuffer<float> sums;

float third(float few[3])
{
    int last = 0;
    last += 4;
    return few[last];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    float few[3] = { 1.0, 2.0, id.x };
    [ForceUnroll]
    for (int i = 0; i < 6; i++)
        few[i] = i;

    float3x2 rows = float3x2(id.x);
    int row = 1;
    row <<= 2;
    float3 color = float3(few[0], id.x, 2.0);
    int before = 2;
    before -= 3;
    sums[0] = third(few) + rows[row].x + color[before];

    // The loop ends before it gets there.
    [ForceUnroll]
    for (int i = 0; i < 4; i++)
    {
        if (i >= 3)
            break;
        sums[1] += few[i];
    }

    // Any index that nobody knows means the only element, but this one is known in the end.
    float one[1];
    [ForceUnroll]
    for (int i = 0; i < 2; i++)
        one[i] = i;
    sums[2] = one[id.x];
}
