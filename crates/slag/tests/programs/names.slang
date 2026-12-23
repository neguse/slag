// The same name for different things, where the place decides which one is meant.
struct Light { float v; }

// The first name is the type, although the member has the same one.
struct Lamp
{
    Light Light;
    float twice() { return Light.v * 2; }
}
namespace room
{
    static Light Light = { 2 };
    float both() { return Light.v + Light.v; }
}
struct Panel { property Light Light { get { return { 5 }; } } }
struct Alias { typedef Light Light; Light l; }
namespace hall { typedef Light Light; static Light x = { 7 }; }
float value(Light Light) { return Light.v; }

[UnscopedEnum] enum Mode { Slow = 3, Fast = 4 }
let Mode = Mode.Fast;

// A type, a function and a constant with one name.
struct scale { int q; }
namespace near
{
    enum class Part { First, Second }
    struct Box { static const int A = 1; static int get() { return 10; } static int both(int x) { return 11; } }
    namespace deep { static const int S = 21; }
    [Differentiable]
    float scale(float x) { return x * x; }
    interface shape { float area(); }
    static const float2x2 size = { 1, 2, 3, 4 };
}
namespace far
{
    // Only what stands behind these names says which of the two is meant.
    enum class Part { Third = 7 }
    struct Box { static const int B = 2; static int get2() { return 20; } static int both(float x) { return 22; } }
    namespace deep { static const int T = 22; }
    static const int shape = 11;
    static const float3 size = { 1, 2, 3 };
    float scale(float2 x) { return x.x + x.y; }
}
using namespace near;
using namespace far;

struct Square : shape
{
    float side;
    float area() { return side * side; }
}
float measure<T : shape>(T t)
{
    int more = shape;
    return t.area() + more;
}

void main()
{
    Lamp lamp = { { 1 } };
    printf("%f %f %f\n", lamp.twice(), lamp.Light.v, value(lamp.Light));
    printf("%f %f\n", room::both(), room::Light.v);
    Panel panel = {};
    Alias alias = { { 6 } };
    printf("%f %f %f\n", panel.Light.v, alias.l.v, hall::x.v);
    Light Light = { 8 };
    printf("%f\n", Light.v);

    scale s = { 12 };
    var d = fwd_diff(near::scale)(diffPair(3.0, 1.0));
    printf("%d %f %f %f %f\n", s.q, scale(1.5), scale(float2(1, 2)), d.p, d.d);
    Square square = { 2 };
    printf("%f\n", measure(square));
    float3 sizes = size;
    printf("%f %f %f\n", sizes.x, sizes.y, sizes.z);
    printf("%d %d %d %d\n", int(Part::Second), int(Part.Third), Box::A, Box.B);
    printf("%d %d %d %d\n", Box::get(), Box.get2(), Box::both(1), Box::both(1.5f));
    printf("%d %d\n", deep::S, deep::T);
}
