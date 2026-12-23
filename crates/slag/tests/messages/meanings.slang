// Names that mean several things, from which the place where they stand has to choose.
namespace warm
{
    static const int tone = 1;
    static const float shade = 1;
    struct Mix { float a; static const int SIZE = 1; }
    enum class Way { In = 1, Out }
    struct Pair<T> { T a; }
    float blend(float x) { return x; }
    interface kind { float get(); }
}
namespace cold
{
    static const int tone = 2;
    static const float3 shade = 2;
    struct Mix { float b; static const int SIZE = 2; }
    enum class Way { In = 2 }
    struct Pair<T> { T b; }
    float blend(float2 x) { return x.x; }
    static const int kind = 3;
}
using namespace warm;
using namespace cold;

cbuffer Sun { float power; }
cbuffer Moon { float power; }
interface IWide { static const int LANES; }
interface IDeep { static const int LANES; }
int lanes<T : IWide & IDeep>() { return T.LANES; }
[UnscopedEnum] enum Order { First, Last }
[UnscopedEnum] enum Place { First, Second }

int over(int x) { return x; }
float over(float x) { return x; }
static const int near = 1;
namespace inner
{
    int near(int x) { return x; }
    int use() { return near(2) + near; }
}
int length<let N : int>() { return N; }
struct Row<let N : int> { int cells[N]; }

// A member hides everything further out that has its name, but not from its own type.
struct Lamp
{
    Row<2> Row;
    Row<3> other;
    float Sort;
    Sort sort;
    int get() { Sort s; return 1; }
}
struct Sort { int a; }

// Here only one of the meanings fits.
float get<T : kind>(T x) { return x.get(); }
static const int count = kind;
float dark() { float x = shade; float3 y = shade; return x + blend(1) + blend(float2(1, 2)); }

void main()
{
    int a = tone;
    a = length<tone>();
    a = length<missing>() + length<int>();
    Row<tone> row;
    Mix m;
    Pair<int> p;
    float2 v = shade;
    float f = power;
    int i = First;
    let g = over;
    int from = Mix::SIZE + int(Way::In);
    from = Mix::a + int(Way::Up);
    over + 1;
    let x = 1;
    let x = 2.0;
    f = x;
}
