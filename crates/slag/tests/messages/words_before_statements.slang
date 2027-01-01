// Words of declarations before something else in a function. They do nothing, but attributes of other places are refused.
RWStructuredBuffer<int> o;
[shader("compute")] [numthreads(1, 1, 1)]
void main(uint i : SV_GroupIndex)
{
    int r = 0;
    switch (i)
    {
        const case 0: r = 1; break;
        [nonsense] case 1: static case 2: no_diff case 3: r = 2;
            const int a = 3;
            r += a;
            break;
        in default: r = 4; break;
    }
    switch (i) { [unroll] case 1: break; layout(location = 1) case 4: const break; }
    uniform r += 1;
    groupshared if (r > 2) { r = 3; }
    nointerpolation { r += 2; }
    layout(location = 1) r *= 2;
    no_diff return;
}
