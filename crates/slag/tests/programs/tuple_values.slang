#lang 2026

typealias Pair = Tuple<int, float>;

struct Holder { Pair pair; Tuple<int2, bool> other; }

Tuple<int, Holder> make(Pair a)
{
    Holder h;
    h.pair = (a._0 + 1, a._1);
    h.other = makeTuple(int2(3, 4), true);
    return (int(a._1), h);
}

int isLess<T : IComparable>(T a, T b) { return a < b ? 1 : 0; }

void swap(inout Tuple<int, int> t)
{
    t._0++;
    t = t._1_0;
}

void compare<T : IComparable>(T a, T b)
{
    printf("%d%d%d%d%d%d\n", int(a == b), int(a != b), int(a < b), int(a <= b), int(a > b), int(a >= b));
}

// A constructor and an extension can take any number of elements.
struct Counted { int count; __init<each T>(expand each T a) { count = countof(T); } }
extension<T, each A, each B> Tuple<T, expand each A, expand each B>
{
    static int half() { return countof(A); }
}
void two<each T, each U>(expand each T a, expand each U b) { printf("%d %d\n", countof(T), countof(U)); }

void main()
{
    let r = make((1, 2.0));
    printf("%d %d %g %d %d\n", r._0, r._1.pair._0, r._1.pair._1, r._1.other._0.y, int(r._1.other._1));
    var t = (1, 2);
    swap(t);
    printf("%d %d\n", t._0, t._1);
    Tuple<int, int> list[2] = { (1, 2), (3, 4) };
    printf("%d\n", list[1]._1);
    printf("%d %d\n", sizeof(Pair), sizeof(Tuple<int8_t, int>));
    Pair zero = {};
    Pair made = Pair(4, 5);
    printf("%d %g\n", zero._0, made._1);

    // The first elements that differ decide.
    compare(makeTuple(1, 2.5, 3u), makeTuple(1, 2.5, 4u));
    compare(makeTuple(1, 2.5, 3u), makeTuple(1, 2.0, 9u));
    compare(makeTuple(1, 2.5, 3u), makeTuple(1, 2.5, 3u));
    compare(makeTuple(), makeTuple());
    compare(((1, 2), 3), ((1, 3), 0));
    float nan = asfloat(0x7fc00000);
    compare(makeTuple(nan, 1), makeTuple(nan, 1));
    printf("%d\n", isLess((1, 2), (1, 3)));

    let joined = concat(makeTuple(1, 2.5, 3u), (7, 8));
    let picked = joined._4_1_0;
    printf("%d %d %d %g %d\n", countof(joined), joined._3, picked._0, picked._1, picked._2);
    printf("%d %d\n", countof(concat((1, 2), makeTuple())), countof(Tuple<>()));

    printf("%d %d\n", Counted().count, Counted(1, 2.0).count);
    printf("%d %d\n", makeTuple(1, 2, 3).half(), makeTuple(1, 2, 3, 4, 5.0).half());
    two(1, 2.0, 3, 4);
    two();
}
