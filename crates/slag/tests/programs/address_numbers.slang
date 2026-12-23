// `intptr_t` and `uintptr_t` are types of their own, although they have the values of other integers.
struct Wrapper<T>
{
}

extension Wrapper<int64_t>
{
    int which() { return 64; }
}

extension Wrapper<intptr_t>
{
    int which() { return 65; }
}

interface INamed
{
    static int name();
}

extension int64_t : INamed
{
    static int name() { return 64; }
}

extension intptr_t : INamed
{
    static int name() { return 65; }
}

#define TYPE(T) void type(T x) { printf("%s\n", #T); }

TYPE(int64_t)
TYPE(uint64_t)
TYPE(int)
TYPE(uint)
TYPE(bool)
TYPE(float)
TYPE(double)
TYPE(intptr_t)
TYPE(uintptr_t)

int which<T>(T x)
{
    return T is intptr_t ? 1 : T is uintptr_t ? 2 : T is int64_t ? 3 : T is uint64_t ? 4 : T is int ? 5 : 6;
}

T twice<T : __BuiltinIntegerType>(T x)
{
    return x + x;
}

void only(int64_t x)
{
    printf("only64\n");
}

void near(int x)
{
    printf("h int\n");
}

void near(uint64_t x)
{
    printf("h u64\n");
}

#define SHOW(E) printf("%s: ", #E); type(E);

void operators()
{
    bool b = true;
    intptr_t i = 1;
    uintptr_t u = 2;
    int64_t l = 3;
    uint64_t v = 4;
    int s = 5;
    uint t = 6;
    float f = 7;
    double d = 8;
    SHOW(i + i)
    SHOW(i + u)
    SHOW(u + i)
    SHOW(i + l)
    SHOW(l + i)
    SHOW(u + v)
    SHOW(v + u)
    SHOW(i + v)
    SHOW(u + l)
    SHOW(i + s)
    SHOW(s + i)
    SHOW(i + t)
    SHOW(u + s)
    SHOW(u + t)
    SHOW(i + f)
    SHOW(i + d)
    SHOW(i + 1)
    SHOW(u + 1)
    SHOW(1ll + i)
    SHOW(i << s)
    SHOW(s << i)
    SHOW(-i)
    SHOW(~u)
    SHOW(i < l)
    SHOW(b ? i : l)
    SHOW(b ? l : i)
    SHOW(b ? i : s)
    SHOW(b ? i : u)
    SHOW(5z)
    SHOW(5uz)
    SHOW(sizeof(int))
    SHOW(i * 2.0)
    SHOW(i % l)
    SHOW(i & v)
    SHOW(l + 5z)
    SHOW(s + 5z)
    SHOW(s + 5uz)
    SHOW(l & 5uz)
    SHOW((int)5z)
    SHOW(i == u)
    SHOW(alignof(int))
    SHOW(i++)
    SHOW(b ? 1 : i)
}

void values()
{
    printf("%lld %lld\n", int64_t(intptr_t.maxValue), int64_t(intptr_t.minValue));
    printf("%llu %llu\n", uint64_t(uintptr_t.maxValue), uint64_t(uintptr_t.minValue));
    intptr_t i = -3; uintptr_t u = 9;
    printf("%d %d %d %d\n", which(i), which(u), which(5z), which(5uz));
    printf("%d %d\n", int(twice(i)), int(twice(u)));
    only(i);
    near(i);
    near(u);
    int k[3z] = { 1, 2, 3 };
    printf("%d %d\n", k[i + 4], k[u - 8]);
    printf("%d\n", int(max(i, 2z)));
    printf("%d\n", int(abs(i)));
    printf("%d %d\n", int(i / 2), int(u % 4));
    printf("%d\n", int(size_t(7) + sizeof(int)));
    switch (i) { case -3: printf("three\n"); break; default: printf("other\n"); }
    bool z = i; printf("%d\n", int(z));
    i += 5; i++; u <<= 2;
    printf("%d %d\n", int(i), int(u));
}

void main()
{
    Wrapper<int64_t> a;
    Wrapper<ssize_t> b;
    printf("%d %d %d %d\n", a.which(), b.which(), int64_t.name(), intptr_t.name());
    operators();
    values();
}
