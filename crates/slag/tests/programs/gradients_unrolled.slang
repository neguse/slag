// Loops with `[ForceUnroll]` whose number of rounds is known only from the generic arguments.

interface ICounted { static const int Size; }
struct Three : ICounted { static const int Size = 3; }

[Differentiable]
float down<T : ICounted>(float x)
{
    float sum = 0;
    [ForceUnroll]
    for (int i = T.Size - 1; i >= 0; --i)
        sum = sum * x + i;
    return sum;
}

[Differentiable]
float halved<let N : int>(float x)
{
    float sum = 0;
    [ForceUnroll]
    for (int i = N; i > 0; i /= 2)
        sum = sum * x + i;
    return sum;
}

[Differentiable]
float shifted<let N : uint>(float x)
{
    float product = 1;
    [ForceUnroll]
    for (uint i = N + 1; i < 64; i = i << 1)
        product *= x;
    return product;
}

void main()
{
    var x = diffPair(2.0f);
    bwd_diff(down<Three>)(x, 1.0);
    printf("%g\n", x.d);
    x = diffPair(2.0f);
    bwd_diff(halved<8>)(x, 1.0);
    printf("%g\n", x.d);
    x = diffPair(2.0f);
    bwd_diff(shifted<3>)(x, 1.0);
    printf("%g\n", x.d);
}
