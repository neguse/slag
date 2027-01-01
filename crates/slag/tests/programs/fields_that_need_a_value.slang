// The values of the fields are the arguments of a constructor that nobody writes, and it stands next to the generic ones.
// It can be called with fewer of them only where the last fields start with something without any help.
struct Point { int a; __init() { a = 50; } }
struct Needs { int a; __init(int x) { a = x; } }
struct Free { int a; __init<let N : int = 3>() { a = N; } }
struct Mixed { int a; __init(int x) { a = x; } __init<let N : int = 3>() { a = N; } }
struct Sure : IDefaultInitializable { int a; }
struct Plain { int a; }
struct Hidden { int a; private int c; }
struct Has { Point v; }
#define MAKES __init<let N : int = 3>(int x = 3) { b = x + 70; }

// Here it needs a value for `k`, so the constructor of the struct runs.
// A type that says how it is made does so for one field, but not for the elements of an array or a tuple.
struct Array { int b = 13; Point k[2]; MAKES }
struct Pair { int b = 13; Tuple<int, Point> k; MAKES }
struct Around { int b = 13; Has k[2]; MAKES }
struct Promise { int b = 13; Sure k[2]; MAKES }
struct Maybe { int b = 13; Optional<int> k[2]; MAKES }
struct Unseen { int b = 13; Hidden k[2]; MAKES }
struct Above { int b = 13; Mixed k; MAKES }
// What a struct promises, or its base, takes the place of that constructor.
struct Kept : IDefaultInitializable { int b = 13; MAKES }
struct Below : Sure { int b = 13; MAKES }
// Without anything to do, it does not exist.
struct Nothing { __init<let N : int = 3>(int x = 3) { printf("made %d\n", x); } }

// Here it needs no value for `k`, so the struct is made from its fields.
struct One { int b = 13; Point k; MAKES }
struct Array2 { int b = 13; Free k[2]; MAKES }
struct Pair2 { int b = 13; Tuple<int, Plain> k; MAKES }
struct Around2 { int b = 13; Has k; MAKES }
struct Unseen2 { int b = 13; Hidden k; MAKES }
struct Any<T> { int b = 13; T k; MAKES }
struct Atom { int b = 13; Atomic<int> k[2]; MAKES }
// A constant takes no value, whatever its type is, and neither does what not everybody sees who sees its struct.
struct Fixed { const Needs k; int b = 13; MAKES }
struct Fixed2 { let k : Needs; int b = 13; MAKES }
public struct Base { Needs k; }
struct Above2 : Base { int b = 13; MAKES }
// That also holds where no constructor is in sight.
struct Order { int a; const int c = 5; int b; }

void main()
{
    Array a;
    Array a2 = {};
    printf("%d %d %d %d\n", a.b, a2.b, Array().b, Array(1).b);
    Pair b;
    Around c;
    Promise d;
    Maybe e;
    Unseen f;
    Above g;
    printf("%d %d %d %d %d %d\n", b.b, c.b, d.b, e.b, f.b, g.b);
    Kept h;
    Kept h2 = { 1 };
    Below i;
    printf("%d %d %d\n", h.b, h2.b, i.b);
    Nothing j;
    Nothing j2 = Nothing();
    Nothing j3 = {};
    Nothing j4 = Nothing(4);

    One k = {};
    printf("%d %d %d\n", k.b, One().b, One(1).b);
    Array2 l = {};
    Pair2 m = {};
    Around2 n = {};
    Unseen2 o = {};
    Any<Needs> p = {};
    Atom q = {};
    printf("%d %d %d %d %d %d\n", l.b, m.b, n.b, o.b, p.b, q.b);
    printf("%d %d %d %d\n", Array2(1).b, Pair2(1).b, Any<Needs>(1).b, Atom(1).b);
    Fixed r = {};
    Fixed2 s = { 1 };
    Above2 t = {};
    printf("%d %d %d %d\n", r.b, s.b, t.b, Above2(1).b);
    Order u = { 1, 2 };
    Order v = { 1, 2, 3 };
    printf("%d %d %d %d\n", u.a, u.b, Order(1, 2).b, v.b);
}
