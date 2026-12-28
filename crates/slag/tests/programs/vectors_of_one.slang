// A vector with one component is a number beside a larger shape, and generic arguments are found although other parts need a conversion.
int how_many<let N : int>(vector<bool, N> v)
{
    int n = 0;
    for (int i = 0; i < N; i++)
        n += v[i] ? 1 : 0;
    return n * 10 + N;
}
void show(float2 v) { printf("%f %f\n", v.x, v.y); }
void show(float1 v) { printf("%f\n", v.x); }
[Differentiable] float grow(float1 x, float1x2 m) { return dot(mul(x, m), mul(transpose(m), x)); }

void main()
{
    float1 one = 2;
    float2 two = { 3, 5 };
    show(one * two);
    show(two - one);
    show(one / two);
    show(one + one);
    // An integer decides the type of both, so the fractions are gone before the calculation.
    int1 count = 2;
    show(count * float2(1.5, 2.5));
    show(count.x * float2(1.5, 2.5));
    float2x2 m = float2x2(1, 2, 3, 4) * one;
    printf("%f %f\n", m[0][1], m[1][0]);
    printf("%d %d\n", int(any(one < two)), int(all(two == one)));

    show(mul(one, float1x2(4, 5)));
    show(mul(float2x1(4, 5), one));
    show(mul(one, float1x1(6)));
    let forward = fwd_diff(grow)(diffPair(float1(3), float1(1)), diffPair(float1x2(3, 5), float1x2(0, 0)));
    printf("%f %f\n", forward.p, forward.d);
    var x = diffPair(float1(3), float1(0));
    var y = diffPair(float1x2(3, 5), float1x2(0, 0));
    bwd_diff(grow)(x, y, 1.0);
    printf("%f %f %f\n", x.d.x, y.d[0][0], y.d[0][1]);

    printf("%d %d %d\n", how_many(int3(1, 0, 7)), how_many(float2(0, 0.5)), how_many(int1(4)));
    bool2 both = and(int2(1, 0), float2(2, 3));
    bool2 either = or(int2(1, 0), float2(0, 0));
    printf("%d%d %d%d\n", int(both.x), int(both.y), int(either.x), int(either.y));
}
