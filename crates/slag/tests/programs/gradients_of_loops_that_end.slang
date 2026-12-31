// A loop whose condition is never true needs no `[MaxIters]`. `do { ... } while (false)` is only a block that `break` can leave.
[Differentiable]
float leaves(float x)
{
    do
    {
        x = x * x;
        if (x > 2) break;
        x = x * 3;
    } while (false);
    return x;
}

[Differentiable]
float goes_on(float x)
{
    do
    {
        x = x * 2;
        if (x > 2) continue;
        x = x * x;
    } while (0);
    return x;
}

[Differentiable]
float never(float x)
{
    while (false) x = x * x;
    for (int i = 0; false; i++) x = x * x;
    return x * 5;
}

void main()
{
    for (int i = 1; i < 3; i++)
    {
        DifferentialPair<float> a = diffPair(float(i) * 0.75), b = a, c = a;
        bwd_diff(leaves)(a, 1.0);
        bwd_diff(goes_on)(b, 1.0);
        bwd_diff(never)(c, 1.0);
        printf("%.2f %.2f %.2f\n", a.d, b.d, c.d);
    }
    printf("%.2f %.2f\n", fwd_diff(leaves)(diffPair(0.75, 1.0)).d, fwd_diff(goes_on)(diffPair(0.75, 1.0)).d);
}
