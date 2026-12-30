// An integer becomes a 'float' when a constraint asks for one.
// Every constraint then speaks of the 'float', also one that the integer could fulfil.

interface INamed { static int name(); int tenths(); }
extension int : INamed { static int name() { return 1; } int tenths() { return -1; } }
extension uint : INamed { static int name() { return 3; } int tenths() { return -3; } }
extension float : INamed { static int name() { return 2; } int tenths() { return int(this * 10); } }

int name<T>(T v) where T : INamed where T : __BuiltinFloatingPointType { return T.name(); }
int tenths<T : INamed & __BuiltinFloatingPointType>(T v) { return v.tenths(); }
int tenthsOfTwo<T, let N : int>(vector<T, N> v) where T : INamed where T : __BuiltinFloatingPointType
{
    return v[0].tenths() + v[1].tenths();
}
int ifNamed<T>(T v) where optional T : INamed where T : __BuiltinFloatingPointType
{
    if (T is INamed)
        return v.tenths();
    return 0;
}

// What the first constraint gives counts for the second one.
interface IHalf { associatedtype Half; Half half(); }
extension int : IHalf { typealias Half = uint; Half half() { return 100; } }
extension float : IHalf { typealias Half = float; Half half() { return this / 2; } }
int tenthsOfHalf<T>(T v) where T : IHalf where T.Half : INamed where T : __BuiltinFloatingPointType
{
    return v.half().tenths();
}

// Only the default says what the second interface is.
interface ISum<U> { float sum(U u); }
extension float : ISum<float> { float sum(float u) { return this + u; } }
int late<T, U = float>(T v) where T : INamed where T : ISum<U> { return T.name() * 100 + int(v.sum(U()) * 10); }

// An optional constraint asks for a type too.
interface ISmall { }
extension float : ISmall { }
int ifSmall<T>(T v) where T : INamed where optional T : ISmall { return T.name() * 10 + (T is ISmall ? 1 : 0); }

// Each constraint that asks for another type counts, and with two of them the function for a 'bool' is closer.
interface IRound { }
extension float : IRound { }
int once<T>(T v) where T : INamed where T : ISmall { return T.name(); }
int once(bool v) { return 9; }
int twice<T>(T v) where T : INamed where T : ISmall where T : IRound { return T.name(); }
int twice(bool v) { return 9; }

void main()
{
    for (int i = 3; i < 5; i++)
    {
        printf("%d %d %d %d\n", name(i), name(uint(i)), tenths(i), tenths(uint(i)));
        printf("%d %d %d %d\n", tenthsOfTwo(int2(i, 7)), ifNamed(i), tenthsOfHalf(i), late(i));
        printf("%d %d %d %d\n", ifSmall(i), ifSmall(float(i)), once(i), twice(i));
    }
}
