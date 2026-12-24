// Values of interfaces and other values that are made from bits.

[anyValueSize(24)]
interface IShape
{
    int area(int k);
}

struct Block : IShape
{
    int side;
    int area(int k) { return side * side * k; }
}

struct Mixed : IShape
{
    bool on;
    int8_t a;
    int16_t b;
    int64_t c;
    float16_t d;
    int area(int k) { return on ? int(a) + int(b) + int(c) + int(d) + k : -1; }
}

struct Part
{
    int8_t x;
    int16_t y;
    int8_t z;
}

struct Zigzag : IShape
{
    Part p[2];
    int area(int k) { return p[0].x + p[0].y * 10 + p[0].z * 100 + p[1].x * 1000 + p[1].z * 10000 + k; }
}

interface ITag { int tag(); }
struct First : ITag { int tag() { return 1; } }
struct Second : ITag { int tag() { return 2; } }

struct Head { int64_t a; int b; }
struct Tail { Head h; int c; Head all[2]; int d; }
struct Words<let N : int> { uint words[N]; }
struct Grid { column_major int2x3 m; }

int use(IShape s, int k) { return s.area(k); }

void show<let N : int>(Words<N> w)
{
    for (int i = 0; i < N; i++)
        printf("%x ", w.words[i]);
    printf("\n");
}

void main()
{
    // The kinds of `area` have different answers for the same bits.
    Words<6> bits;
    for (int i = 0; i < 6; i++)
        bits.words[i] = 0x010101 * (i + 1);
    IShape shape = Block(3);
    if (bits.words[0] == 1)
        shape = Mixed(true, 1, 2, 3, 4);
    if (bits.words[0] == 2)
        shape = Zigzag();
    printf("%d\n", use(shape, 2));

    // The numbers follow the names of the types.
    for (uint i = 0; i < 3; i++)
        printf("%d\n", use(createDynamicObject<IShape>(i, bits), 1));
    // No type of the interface reads more than the first 24 bytes.
    Words<9> more = {};
    for (int i = 0; i < 6; i++)
        more.words[i] = bits.words[i];
    for (uint i = 0; i < 3; i++)
        printf("%d\n", use(createDynamicObject<IShape>(i, more), 1));
    for (uint i = 0; i < 2; i++)
        printf("%d\n", createDynamicObject<ITag>(i).tag());
    ITag tag = First();
    if (bits.words[0] == 1)
        tag = Second();
    printf("%d\n", tag.tag());

    // Nothing fills the end of a struct, so what follows it can start there.
    Tail tail = { { 1, 2 }, 3, { { 4, 5 }, { 6, 7 } }, 8 };
    show(reinterpret<Words<12>>(tail));
    show(bit_cast<Words<12>>(tail));

    // Only `reinterpret` reads a matrix in the order of the memory.
    Grid grid;
    grid.m = int2x3(1, 2, 3, 4, 5, 6);
    show(reinterpret<Words<6>>(grid));
    printf("%d\n", reinterpret<int>(uint16_t(65534)));
    printf("%d\n", int(reinterpret<int8_t>(0x7f05)));
}
