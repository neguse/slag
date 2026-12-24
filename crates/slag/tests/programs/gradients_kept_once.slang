// The way back needs values of all rounds of a loop, but those that the loop does not change only once.

[Differentiable]
float nested(float x)
{
    float sum = 0;
    float power = x;
    [MaxIters(3)]
    for (int i = 0; i < 3; ++i)
    {
        // The same in all rounds of the inner loop, but not in those of the outer one.
        float y = power * power;
        [MaxIters(2)]
        for (int j = 0; j < 2; ++j)
            sum += y * y * (j + 1);
        y = y * x;
        sum += y * y;
        power = power * x;
    }
    return sum;
}

[Differentiable]
float sometimes(float x, no_diff int at)
{
    float outside = x * x;
    float sum = 0;
    [MaxIters(4)]
    for (int i = 0; i < 4; ++i)
    {
        if (i == at)
            sum += outside * outside;
    }
    outside = outside * x;
    return sum + outside * outside;
}

[Differentiable]
void grow(inout float x) { x = x * x; }

[Differentiable]
float called(float x)
{
    float sum = 0;
    [MaxIters(2)]
    for (int i = 0; i < 2; ++i)
    {
        sum += x * x;
        grow(x);
    }
    return sum;
}

void main()
{
    for (int i = 1; i <= 2; ++i)
    {
        var x = diffPair(float(i));
        bwd_diff(nested)(x, 1.0);
        printf("%g\n", x.d);
    }
    for (int at = 3; at <= 4; ++at)
    {
        var x = diffPair(2.0f);
        bwd_diff(sometimes)(x, at, 1.0);
        printf("%g\n", x.d);
    }
    var x = diffPair(2.0f);
    bwd_diff(called)(x, 1.0);
    printf("%g\n", x.d);
}
