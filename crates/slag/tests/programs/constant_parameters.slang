// What a function knows about the parameters with `constexpr`.

int weigh(constexpr int kind, int x)
{
    static_assert(kind < 3, "there are three kinds");
    if (kind == 0)
        return x;
    switch (kind)
    {
    case 1: return x * 10;
    default: return x * 100;
    }
}
int outer(constexpr int kind, constexpr bool twice, int x)
{
    static_assert(!twice || kind != 0, "nothing to do twice");
    let once = weigh(kind, x);
    return twice ? weigh(kind, once) : once;
}
[ForceInline] int inlined(constexpr uint kind, int x) { static_assert(kind == 7, "only seven"); return x + int(kind); }

T sized<T : __BuiltinArithmeticType>(constexpr int bits, T x)
{
    static_assert(bits == sizeof(T) * 8, "the number of bits is another one");
    return x + x;
}

static const int KIND = 2;

void main()
{
    printf("%d %d %d\n", weigh(0, 3), weigh(1, 3), weigh(KIND, 3));
    printf("%d %d %d\n", outer(0, false, 4), outer(1, true, 4), outer(2, false, 4));
    printf("%d\n", inlined(7, 1));
    printf("%d %g\n", sized(32, 21), sized(32, 1.5));
    for (int i = 0; i < 2; i++)
        printf("%d\n", weigh(1, i));
}
