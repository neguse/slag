// Functions with generic parameters that do what an interface asks for, although they ask for less or in another order.

interface IName { static int name(); }
interface ISize { int size(); }
interface ICount : ISize { int count(); }
extension int : IName, ICount
{
    static int name() { return 1; }
    int size() { return this * 10; }
    int count() { return this * 100; }
}

interface IBox : IDifferentiable
{
    __init<T : __BuiltinFloatingPointType & IName>(T value);
    int show<T : ICount & IName>(T value);
    int sum<T, U>(T a, U b) where T : ICount, IName where U : ISize;
    int all<T : ICount, let N : int>(T values[N]);
    static int none<T : IName>();
    [Differentiable] float scaled<T : __BuiltinFloatingPointType & IName>(T by);
}
extension float : IName { static int name() { return 2; } }
extension double : IName { static int name() { return 3; } }

// The same, word by word.
struct Same : IBox
{
    float held;
    __init<T : __BuiltinFloatingPointType & IName>(T value) { held = __realCast<float>(value) + T.name(); }
    int show<T : ICount & IName>(T value) { return value.count() + value.size() + T.name(); }
    int sum<T, U>(T a, U b) where T : ICount, IName where U : ISize { return a.count() + b.size() + T.name(); }
    int all<T : ICount, let N : int>(T values[N]) { return values[N - 1].count(); }
    static int none<T : IName>() { return T.name(); }
    [Differentiable] float scaled<T : __BuiltinFloatingPointType & IName>(T by) { return held * __realCast<float>(by) * T.name(); }
}
// Every function asks for less.
struct Less : IBox
{
    float held;
    __init<T : __BuiltinFloatingPointType>(T value) { held = __realCast<float>(value); }
    int show<T : ISize>(T value) { return value.size(); }
    int sum<T, U>(T a, U b) where T : IName where U : ISize { return b.size() + T.name(); }
    int all<T : ISize, let N : int>(T values[N]) { return values[N - 1].size(); }
    static int none<T>() { return 7; }
    [Differentiable] float scaled<T : __BuiltinFloatingPointType>(T by) { return held * __realCast<float>(by); }
}
// The same constraints stand in another order.
struct Turned : IBox
{
    float held;
    __init<T : IName & __BuiltinFloatingPointType>(T value) { held = __realCast<float>(value) - T.name(); }
    int show<T : IName & ICount>(T value) { return value.count() - T.name(); }
    int sum<T, U>(T a, U b) where U : ISize where T : IName, ICount { return a.count() - b.size() - T.name(); }
    int all<T : ICount, let N : int>(T values[N]) { return values[0].count(); }
    static int none<T : IName>() { return -T.name(); }
    [Differentiable] float scaled<T : IName & __BuiltinFloatingPointType>(T by) { return held * __realCast<float>(by) / T.name(); }
}

typealias Both = IName & __BuiltinFloatingPointType;
interface IMade : IDifferentiable { [Differentiable] __init<T : Both>(T value); }
struct Made : IMade
{
    float held;
    [Differentiable] __init<T : __BuiltinFloatingPointType>(T value) { held = __realCast<float>(value * value); }
}
[Differentiable] T make<T : IMade>(double x) { return T(x); }
[Differentiable] float made(double x) { return make<Made>(x).held; }

[Differentiable] float scaled<T : IBox>(T box, float by) { return box.scaled(by); }

void test<T : IBox>(NativeString name)
{
    T box = T(1.5);
    int values[2] = { 4, 5 };
    printf("%s: %d %d %d %d %g\n", name, box.show(3), box.sum(2, 6), box.all(values), T.none<double>(), scaled(box, 2.0f));
    var by = diffPair(2.0f);
    var held = diffPair(box);
    bwd_diff(scaled<T>)(held, by, 1.0f);
    printf("  %g %g\n", fwd_diff(scaled<T>)(diffPair(box), diffPair(2.0f, 1.0f)).d, by.d);
}

void main()
{
    test<Same>("same");
    test<Less>("less");
    test<Turned>("turned");
    var x = diffPair(3.0l);
    bwd_diff(made)(x, 1.0);
    printf("made: %g %g\n", made(3.0l), x.d);
}
