// A value that is made as a whole runs the constructor of its type.
// What a list leaves out runs no constructor of its own, but its fields start as their declarations say.
struct Plain { int a = 5; int b; }
struct Made { int a = 5; int b; __init() { b = 7; } }
struct Holds { Made m; int c = 2; }
struct Derived : Plain { int c = 3; }
struct Box<T> { T v; int w = 3; }
struct Boxes<T> { T v[2]; int w = 3; }
struct Flat<T> { int w; T v; }
struct Sure<T : IDefaultInitializable> { T v; int w = 3; }
struct Ready : IDefaultInitializable { int a = 5; int b; __init() { b = 7; } }
struct Fixed { Box<Plain> inner; int z = 4; }
struct Below<T> : Plain { T v; }

void show(Plain p) { printf("%d %d\n", p.a, p.b); }
void show(Made m) { printf("%d %d\n", m.a, m.b); }

void main()
{
    Made whole = {};
    show(whole);
    show(Made());
    Made none[2] = {};
    show(none[1]);
    Made one[2] = { {} };
    show(one[0]);
    show(one[1]);

    Plain some[3] = { { 1 }, { 2, 3 } };
    show(some[0]);
    show(some[1]);
    show(some[2]);

    // Fields of a part start as in every other value.
    Holds holds[2] = {};
    show(holds[1].m);
    Derived derived[2] = {};
    printf("%d %d\n", derived[1].a, derived[1].c);
    Tuple<int, Plain> tuple = {};
    show(tuple._1);
    Tuple<int, Made> tuples[2] = {};
    show(tuples[1]._1);

    // The declaration of a struct does not know its arguments.
    Box<Plain> box = {};
    show(box.v);
    show(Box<Plain>().v);
    Boxes<Plain> boxes = {};
    show(boxes.v[1]);
    Fixed fixed = {};
    show(fixed.inner.v);
    Flat<Plain> flat = { 1 };
    show(flat.v);
    // A constraint can say more.
    Sure<Ready> sure = {};
    printf("%d %d\n", sure.v.a, sure.v.b);

    // Outside of a declaration they are known.
    Box<Plain> list[2] = {};
    show(list[1].v);
    Box<Made> given = { {} };
    show(given.v);
    Box<Plain> from_zero = (Box<Plain>)0;
    show(from_zero.v);
    Box<Made> made_from_zero = (Box<Made>)0;
    show(made_from_zero.v);
    // Only plain data are filled part by part.
    Below<Plain> below = (Below<Plain>)0;
    printf("%d %d\n", below.a, below.v.a);
    Below<Plain> belows[2] = {};
    printf("%d %d\n", belows[1].a, belows[1].v.a);
    Box<Plain> argument = Box<Plain>({});
    show(argument.v);
    // The list gives a value to the first field.
    show(Plain({}));

    // Many parts are filled in a loop.
    Plain many[100] = { { 1 } };
    int sum = 0;
    for (int i = 0; i < 100; i++)
        sum += many[i].a;
    printf("%d %d %d\n", many[0].a, many[99].a, sum);
}
