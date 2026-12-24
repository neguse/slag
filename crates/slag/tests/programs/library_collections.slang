// What the module `slang.collections` gives to shaders: values that are identical, and hashes that fit to that.
// Which pairs are identical is what upstream's own test of the module expects.
import slang.collections;

void report<T : IHashable>(T a, T b)
{
    let identical = a.isIdenticalTo(b);
    if (identical != b.isIdenticalTo(a))
        printf(" (not symmetric)");
    if (identical && a.getHashCode() != b.getHashCode())
        printf(" (hashes differ)");
    printf(" %d", int(identical));
}

enum Color
{
    Red,
    Green,
    Blue,
}

enum Small : uint8_t
{
    A = 200,
    B = 201,
}

struct Cell : IHashable
{
    int column;
    Color color;
    float weight;

    // It is no part of a value.
    static int cellCount = 0;
}

struct Size
{
    int width;
    int height;
}
extension Size : IHashable {}

struct Pair<T : IHashable> : IHashable
{
    T first;
    T second;
}

struct Shape : IHashable
{
    Size size;
    float3 points[2];
    Pair<Color> colors;
    Optional<int> owner;
}

struct Unit : IHashable {}

// A struct that has its own methods keeps them.
struct Tagged : IHashable
{
    int id;
    int note;
    HashCode getHashCode() { return id.getHashCode(); }
    bool isIdenticalTo(Tagged other) { return id == other.id; }
}

struct OnlyHash : IHashable
{
    int id;
    HashCode getHashCode() { return 7; }
}

struct OnlyIdentical : IHashable
{
    int id;
    static int comparisons = 0;
    bool isIdenticalTo(OnlyIdentical other)
    {
        comparisons++;
        return id == other.id;
    }
}

// The type of a field says what is identical, also in an extension.
struct Named
{
    int id;
    int note;
}
extension Named : IHashable
{
    HashCode getHashCode() { return id.getHashCode(); }
    bool isIdenticalTo(Named other) { return id == other.id; }
}
struct Labelled : IHashable
{
    Named named;
    int number;
}

struct Flags : IHashable
{
    uint visible : 1;
    uint layer : 7;
}

Flags makeFlags(uint visible, uint layer)
{
    // What the other bits are does not matter.
    Flags flags = bit_cast<Flags>(0xABCDEF00u + visible);
    flags.visible = visible;
    flags.layer = layer;
    return flags;
}

float makeNaN(float zero) { return zero / zero; }

void main()
{
    printf("numbers:");
    report(3, 3);
    report(3, 4);
    report(uint8_t(200), uint8_t(200));
    report(uint8_t(200), uint8_t(201));
    report(int64_t(1) << 40, int64_t(1) << 40);
    report(int64_t(1) << 40, int64_t(1) << 41);
    report(true, true);
    report(true, false);
    printf("\nfloats:");
    report(1.5f, 1.5f);
    report(1.5f, 2.5f);
    report(0.0f, -0.0f);
    let nan = makeNaN(0.0f);
    report(nan, nan);
    report(nan, 1.0f);
    report(1.5lf, 1.5lf);
    report(0.0lf, -0.0lf);
    report(half(1.5), half(1.5));
    report(half(1.5), half(2.5));
    printf("\nenums:");
    report(Color.Green, Color.Green);
    report(Color.Green, Color.Blue);
    report(Small.B, Small.B);
    report(Small.A, Small.B);

    printf("\nvectors:");
    report(int3(1, 2, 3), int3(1, 2, 3));
    report(int3(1, 2, 3), int3(1, 2, 4));
    report(float2(0, 1), float2(-0.0f, 1));
    report(bool2(true, false), bool2(true, false));
    report(float2x2(1, 2, 3, 4), float2x2(1, 2, 3, 4));
    report(float2x2(1, 2, 3, 4), float2x2(1, 2, 3, 5));
    printf("\narrays:");
    int a[3] = { 1, 2, 3 };
    int b[3] = { 1, 2, 4 };
    report(a, a);
    report(a, b);
    printf("\ntuples:");
    report(makeTuple(1, 2.0f, true), makeTuple(1, 2.0f, true));
    report(makeTuple(1, 2.0f, true), makeTuple(1, 2.0f, false));
    printf("\noptionals:");
    Optional<int> absent = none;
    Optional<int> five = 5;
    Optional<int> six = 6;
    report(absent, absent);
    report(five, five);
    report(five, six);
    report(absent, five);
    printf("\npointers:");
    int storage = 7;
    int other = 7;
    report(__getAddress(storage), __getAddress(storage));
    report(__getAddress(storage), __getAddress(other));

    printf("\nstructs:");
    report(Cell(1, Color.Red, 0.5), Cell(1, Color.Red, 0.5));
    report(Cell(1, Color.Red, 0.5), Cell(2, Color.Red, 0.5));
    report(Cell(1, Color.Red, 0.5), Cell(1, Color.Blue, 0.5));
    report(Cell(1, Color.Red, 0.0), Cell(1, Color.Red, -0.0));
    report(Size(1, 2), Size(1, 2));
    report(Size(1, 2), Size(2, 1));
    report(Pair<int>(1, 2), Pair<int>(1, 2));
    report(Pair<int>(1, 2), Pair<int>(1, 3));
    report(Unit(), Unit());
    Shape shape = { { 1, 2 }, { 0.0, 1.0 }, { Color.Red, Color.Green }, none };
    Shape owned = shape;
    owned.owner = 5;
    Shape moved = shape;
    moved.points[1].y = 2;
    report(shape, shape);
    report(shape, owned);
    report(shape, moved);

    printf("\nown methods:");
    report(Tagged(1, 10), Tagged(1, 20));
    report(Tagged(1, 10), Tagged(2, 10));
    report(OnlyHash(1), OnlyHash(1));
    report(OnlyHash(1), OnlyHash(2));
    report(OnlyIdentical(1), OnlyIdentical(1));
    report(OnlyIdentical(1), OnlyIdentical(2));
    printf(" hash %d, comparisons %d", int(OnlyHash(5).getHashCode()), OnlyIdentical.comparisons);
    printf("\nmethods of fields:");
    report(Labelled({ 1, 10 }, 3), Labelled({ 1, 20 }, 3));
    report(Labelled({ 1, 10 }, 3), Labelled({ 2, 10 }, 3));
    report(Labelled({ 1, 10 }, 3), Labelled({ 1, 10 }, 4));
    printf("\nbits:");
    report(makeFlags(0, 3), makeFlags(0, 3));
    report(makeFlags(0, 3), makeFlags(1, 3));
    report(makeFlags(1, 3), makeFlags(1, 4));

    let ab = combineHash(1, 2);
    let ba = combineHash(2, 1);
    printf("\norder: %d %d", int(ab != ba), int(ab == combineHash(1, 2)));
    // The first field starts the hash, and the others are added to it.
    printf("\nsame: %d %d\n", int(Size(1, 2).getHashCode() == combineHash((1).getHashCode(), (2).getHashCode())), int(Unit().getHashCode()));
}
