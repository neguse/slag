// All fields of a struct that conforms to `IDefaultInitializable` start with something, whatever constructors it has.
struct Plain { int a = 5; int b; }
struct Made { int a = 5; int b; __init() { b = 7; } }
struct Needs { int a = 5; int b; __init(int x) { b = x; } }
void show(Plain p) { printf("%d %d\n", p.a, p.b); }
void show(Made m) { printf("%d %d\n", m.a, m.b); }
void show(Needs n) { printf("%d %d\n", n.a, n.b); }

struct All : IDefaultInitializable { int a = 3; int b; Plain p; Made m; Needs n; Plain list[2]; Tuple<int, Plain> t; }
struct WithArgument : IDefaultInitializable { int a = 3; int b; Plain p; __init(int x) { b = x; } }
struct Written : IDefaultInitializable { int a = 3; int b; Plain p; __init() { b = 8; } }
struct Closed : IDefaultInitializable { int a = 3; int b; private __init() { b = 8; } }
struct Extended { int a = 3; int b; Plain p; }
extension Extended : IDefaultInitializable {}
interface IStarts : IDefaultInitializable { int first(); }
struct Through : IStarts { int a = 3; Plain p; int first() { return p.a; } }
struct Below : Written, IDefaultInitializable { int c = 6; Plain q; }
struct Open<T> : IDefaultInitializable { int a = 3; T v; }
struct Sure<T : IDefaultInitializable> : IDefaultInitializable { T v; }

void main()
{
    All all;
    printf("%d %d\n", all.a, all.b);
    show(all.p);
    show(all.m);
    // A constructor that needs arguments cannot run, so all of it is zero.
    show(all.n);
    show(all.list[1]);
    show(all.t._1);

    WithArgument without;
    printf("%d %d %d\n", without.a, without.b, without.p.a);
    WithArgument with = WithArgument(9);
    printf("%d %d %d\n", with.a, with.b, with.p.a);
    Written written;
    printf("%d %d %d\n", written.a, written.b, written.p.a);
    // Whoever knows the interface can ask for a value.
    Closed closed;
    Closed also_closed = {};
    printf("%d %d\n", closed.b, also_closed.b);
    Extended extended;
    printf("%d %d %d\n", extended.a, extended.b, extended.p.a);
    Through through;
    printf("%d %d\n", through.a, through.first());
    Below below;
    printf("%d %d %d %d\n", below.b, below.p.a, below.c, below.q.a);

    // The declaration does not know its argument, but a constraint can say something about it.
    Open<Plain> open;
    printf("%d %d\n", open.a, open.v.a);
    Sure<Written> sure;
    printf("%d %d\n", sure.v.a, sure.v.b);
}
