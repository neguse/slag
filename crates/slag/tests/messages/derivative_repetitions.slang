// How often a loop runs at most has to be known while compiling, and only loops can say it.
[[vk::constant_id(0)]] const int COUNT = 3;
static int limit = 4;

[Differentiable] float of_host(float x)
{
    [MaxIters(COUNT)] for (int i = 0; i < COUNT; i++) x *= x;
    return x;
}
[Differentiable] float of_values(float x, int n)
{
    [MaxIters(limit)] while (x < 10) x *= x;
    [ForceUnroll(n)] while (x < 20) x *= x;
    [MaxIters] while (x < 30) x *= x;
    [MaxIters(true ? 4 : 5)] while (x < 40) x *= x;
    // HLSL has this one, and there it is only a wish.
    [unroll(n)] for (int i = 0; i < 3; i++) x *= x;
    return x;
}
int generic<let N : int>(int x)
{
    [MaxIters(N * 2)] while (x < 10) x++;
    return x;
}

[MaxIters(2)] struct Wrong { [ForceUnroll] int field; }
[ForceUnroll] int misplaced([MaxIters(2)] int x)
{
    [MaxIters(2)] int y = x;
    [MaxIters(2)] if (y > 2) y = 2;
    [MaxIters(4)] inner: while (y < 4) y++;
    return y;
}

void main() { }
