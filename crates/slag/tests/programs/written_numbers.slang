// What an integer that stands in the source as a number does to the types around it.

static int i = 1000;

void show(int16_t2 v) { printf("int16_t2 %d %d\n", int(v.x), int(v.y)); }
void show(uint16_t2 v) { printf("uint16_t2 %d %d\n", int(v.x), int(v.y)); }
void show(int2 v) { printf("int2 %d %d\n", v.x, v.y); }
void show(uint2 v) { printf("uint2 %u %u\n", v.x, v.y); }
void show(int64_t2 v) { printf("int64_t2 %d %d\n", int(v.x), int(v.x >> 32)); }
void show(uint64_t2 v) { printf("uint64_t2 %d %d\n", int(v.x), int(v.x >> 32)); }
void show(float2 v) { printf("float2 %d %d\n", int(v.x), int(v.y)); }

void take(uint16_t x) { printf("uint16_t %d\n", int(x)); }
void take(float x) { printf("float %d\n", int(x)); }

struct Pair
{
    int a = 7;
    int b = 5;
}
void show(Pair p) { printf("%d %d\n", p.a, p.b); }

[numthreads(1, 1, 1)]
void main()
{
    // A vector that is made of one number with another type keeps its type beside a number that fits.
    show(int16_t2(i) * 39);
    show(39 * int16_t2(i));
    show((uint16_t2)i * 300);
    show(uint2(i) - 1001ll);
    show(int64_t2(i) * 39ull);
    show(bool2(i) * 39ll);
    show(int16_t2(i) & ~7);
    show(int16_t2(uint16_t1(uint16_t(i))) * 39);
    show(int2(int8_t2(i) == 232));

    // Otherwise the wider type wins.
    int16_t2 v = int16_t2(i);
    show(v * 39);
    show(int16_t2(i) * (39));
    show(int16_t2(i) * i);
    show(int16_t2(i) * 70000);
    show(int16_t2(int16_t(i)) * 39);
    show(-int16_t2(i) * 39);
    show(int16_t2(int2(i)) * 39);
    show(int16_t2(i, i) * 39);
    show(int2(v == 232));
    show(int16_t2(i) * 1.5);

    // A sign belongs to the number, and so does a cast to the type that it has.
    take(1);
    take(-1);
    take(~1);
    take(int(1));
    take((int)1);
    // Everything else is an expression.
    take((1));
    take(-(1));
    take(uint(1));
    take(1 + 0);
    take((int)0);

    // `(ty)0` is what the type starts with.
    show((Pair)0);
    show((Pair)-0);
    show((Pair)int(0));
    // All others are numbers for its first part.
    show((Pair)(0));
    show((Pair)(int)0);
    show((Pair)~-1);
    show(Pair(0));
}
