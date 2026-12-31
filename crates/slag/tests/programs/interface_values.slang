// Values of interfaces inside of other values, and what is known about their types.

interface IThing { int get(); }
interface INamed { int name(); }
interface ISpecial : IThing { int extra(); }
struct One : IThing { int v; int get() { return v; } }
struct Two : IThing { int v; int get() { return v * 2; } }
struct Both : IThing & INamed { int v; int get() { return v + 1; } int name() { return 7; } }
struct Special : ISpecial { int get() { return 50; } int extra() { return 51; } }

struct Base { int b; }
struct Derived : Base { int d; }

struct Holder { IThing first; int between; IThing second; }

IThing pick(int i)
{
    if (i == 0)
        return One(3);
    if (i == 1)
        return Two(4);
    return Both(5);
}

int sum(Holder h) { return h.first.get() * 100 + h.between * 10 + h.second.get(); }
int maybe(Optional<IThing> t) { return t.hasValue ? t.value.get() : -1; }
int pair(Tuple<int, IThing> t) { return t._0 * 100 + t._1.get(); }

// The nearer constraint wins.
int rank<T>(T t) { return 0; }
int rank<T : IThing>(T t) { return 1; }
int rank<T : ISpecial>(T t) { return 2; }

// The type of the variable is known, although it is written as the interface.
int known()
{
    IThing a = One(8);
    IThing b = a;
    int r = b.get();
    a = One(9);
    r = r * 10 + a.get();
    return b is One ? r : -1;
}

// Here it is not, because a call can put something else into the variable.
void swap(inout IThing t) { t = Two(t.get()); }
int changed()
{
    IThing a = One(8);
    swap(a);
    return a.get();
}

int in_a_loop()
{
    IThing a = One(1);
    int r = 0;
    for (int i = 0; i < 4; i++)
    {
        r = r * 10 + a.get();
        if (i % 2 == 0)
            a = Two(i + 1);
        else
            a = One(i + 4);
    }
    return r;
}

interface IMaker
{
    associatedtype Item : IThing;
    Item make(int v);
    int use(Item i);
}
struct OneMaker : IMaker { typealias Item = One; One make(int v) { return One(v); } int use(One i) { return i.v; } }
struct TwoMaker : IMaker { typealias Item = Two; Two make(int v) { return Two(v); } int use(Two i) { return -i.v; } }
IMaker maker(int i)
{
    if (i == 0)
        return OneMaker();
    return TwoMaker();
}
int make_and_use(int i)
{
    let m = maker(i);
    typealias Item = m.Item;
    Item x = m.make(6);
    m.Item y = x;
    return m.use(y) * 100 + x.get();
}

// The method of the struct returns a struct where the interface asks for a value of an interface.
interface IStack<let N : int> { IStack<N - K> pop<let K : int>(); int size(); }
struct Stack<let N : int> : IStack<N>
{
    Stack<N - K> pop<let K : int>() { return Stack<N - K>(); }
    int size() { return N; }
}
int popped<let N : int, T : IStack<N>>(T s) { return s.pop<2>().size(); }

// Every enum is a number when the type behind it is one.
interface INumber { uint number(); }
extension int : INumber { uint number() { return asuint(this) + 1; } }
extension<T : __EnumType> T : INumber where T.__Tag : INumber
{
    uint number() { return __slang_noop_cast<T.__Tag>(this).number(); }
}
enum Level : int { Low = 3, High = 20 }
uint number_of(INumber n) { return n.number(); }

// A method that changes nothing fulfils a requirement that may change the value.
interface ICounter { [mutating] int next(); property int count { get; [mutating] set; } }
struct Still : ICounter
{
    int n;
    int next() { return n + 1; }
    property int count { get { return n; } set { n = newValue; } }
}
struct Counter : ICounter
{
    int n;
    [mutating] int next() { return ++n; }
    property int count { get { return n; } set { n = newValue; } }
}
ICounter counter(int n) { if (n == 0) return Still(5); return Counter(5); }
int count_on(int n)
{
    ICounter c = counter(n);
    int first = c.next();
    int second = c.next();
    c.count = 20;
    return first * 10000 + second * 100 + c.next();
}

void main()
{
    int n = 0;
    printf("%d %d %d\n", pick(n).get(), pick(n + 1).get(), pick(n + 2).get());
    Holder h = { pick(n), 1, pick(n + 1) };
    printf("%d\n", sum(h));
    IThing one = pick(n);
    Optional<IThing> some = one;
    printf("%d %d\n", maybe(some), maybe(none));
    Tuple<int, IThing> two = { 2, one };
    printf("%d\n", pair(two));
    printf("%d %d %d\n", rank(1), rank(One(1)), rank(Special()));
    printf("%d %d %d\n", known(), changed(), in_a_loop());
    printf("%d %d\n", make_and_use(n), make_and_use(n + 1));
    printf("%d\n", popped(Stack<5>()));
    Derived d;
    d.b = 11;
    d.d = 12;
    if (let b = d as Base)
        printf("%d\n", b.b);
    printf("%d %d\n", number_of(Level.High), number_of(5));
    printf("%d %d\n", count_on(n), count_on(n + 1));
}
