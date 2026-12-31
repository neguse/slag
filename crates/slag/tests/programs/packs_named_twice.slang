// A pack can stand more than once in what each element of an argument is.
interface IArea { int area(); }
struct Three : IArea { int area() { return 3; } }
struct Five : IArea { int area() { return 5; } }

struct Pair<A, B> { A a; B b; }
struct Ten<T : IArea> : IArea { T inner; int area() { return inner.area() + 10; } }
struct Both<A : IArea, B : IArea> : IArea { A a; B b; int area() { return a.area() * 10 + b.area(); } }

int count<each T>(expand Pair<each T, each T> pairs) { return countof(T); }
int nested<each T>(expand Pair<each T, Pair<each T, each T> > pairs) { return countof(T); }

int areas<each T : IArea>(expand Ten<Ten<each T> > values)
{
    int all = 0;
    expand all = all * 100 + (each values).area();
    return all;
}
int both<each T : IArea>(expand Both<each T, each T> values)
{
    int all = 0;
    expand all = all * 100 + (each values).area();
    return all;
}
int handed_on<each T>(expand Pair<each T, each T> pairs) { return count(expand each pairs) * 10; }

extension<each T> Pair<Tuple<expand each T>, Tuple<expand each T> > : IArea { int area() { return countof(T); } }
int area<T : IArea>(T value) { return value.area(); }

void main()
{
    Pair<int, int> ints = {};
    Pair<float, float> floats = {};
    Pair<int, Pair<int, int> > inside = {};
    printf("%d %d %d\n", count(), count(ints), count(ints, floats));
    printf("%d %d\n", nested(inside), handed_on(floats, ints, ints));

    Ten<Ten<Three> > three = {};
    Ten<Ten<Five> > five = {};
    printf("%d %d\n", areas(three, five), areas(five));

    Both<Three, Three> threes = {};
    Both<Five, Five> fives = {};
    printf("%d\n", both(fives, threes));

    Pair<Tuple<int, float>, Tuple<int, float> > tuples = {};
    printf("%d\n", area(tuples));
}
