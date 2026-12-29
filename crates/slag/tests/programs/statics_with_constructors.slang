// A `static` variable without an initial value starts with what the constructor of its type makes.
struct WithEmpty { int a; int b; __init() { a = 7; b = 8; } }
struct WithDefault { int a; __init(int x = 5) { a = x; } }
struct Promises : IDefaultInitializable { int a; int b = 3; }
struct Generic<T : __BuiltinFloatingPointType> { T a; T b; __init() { a = T(2.0); b = a; } }

static WithEmpty with_empty;
static WithDefault with_default;
static Promises promises;
static Generic<float> generic;
static Optional<int> optional;

struct Has { static WithEmpty own; }
struct GenericHas<T : __BuiltinFloatingPointType> { static Generic<T> own; }
namespace Inner { static WithEmpty inside; }

// They run in the order of the source.
static int count = 3;
struct Counts { int a; __init() { a = count++; } }
static Counts first;
static Counts second;
static int last = count;

// The variable of a function keeps what the last call has left.
int step()
{
    static WithEmpty kept;
    kept.a++;
    return kept.a;
}

void main()
{
    printf("%d %d\n", with_empty.a, with_empty.b);
    printf("%d\n", with_default.a);
    printf("%d %d\n", promises.a, promises.b);
    printf("%f %f\n", generic.a, generic.b);
    printf("%d\n", int(optional.hasValue));
    printf("%d %f %d\n", Has::own.b, GenericHas<float>::own.b, Inner::inside.a);
    printf("%d %d %d\n", first.a, second.a, last);
    step();
    printf("%d\n", step());
}
