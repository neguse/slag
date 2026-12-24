// Counts how often each accessor is called, because the way in which a value is used decides which one it is.
struct Pair
{
    int a;
    int b;
    [mutating] void change() { a += 1; }
}
struct Pairs
{
    Pair items[2];
    int gets, sets, refs;
    __subscript(int i) -> Pair
    {
        [mutating] get { gets++; return items[i]; }
        [mutating] set { sets++; items[i] = newValue; }
        [mutating] ref { refs++; return items[i]; }
    }
}
struct Counters
{
    int items[2];
    int gets, refs;
    __subscript(int i) -> int
    {
        [mutating] get { gets++; return items[i]; }
        [mutating] ref { refs++; return items[i]; }
    }
}
struct Stored
{
    int items[2];
    int sets, refs;
    __subscript(int i) -> int
    {
        [mutating] set { sets++; items[i] = newValue; }
        [mutating] ref { refs++; return items[i]; }
    }
}
struct Row
{
    int items[2];
    __subscript(int i) -> int { get { return items[i]; } [mutating] ref { return items[i]; } }
}
struct Holder
{
    Row inner;
    int sets;
    property Row row { get { return inner; } set { inner = newValue; sets++; } }
}

void add(inout int n) { n += 10; }
void fill(out int n) { n = 4; }
int next(inout int n) { n += 1; return n - 1; }
int look(__constref int n) { return n; }

void main()
{
    // All of a value goes through `get` and `set`, a part of it through `ref`.
    Pairs p = {};
    Pair one = { 1, 2 };
    p[0] = one;
    printf("whole %d%d%d\n", p.gets, p.sets, p.refs);
    p[0].b = 7;
    printf("part %d%d%d\n", p.gets, p.sets, p.refs);
    one = p[0];
    printf("read %d%d%d %d\n", p.gets, p.sets, p.refs, one.b);
    p[0].b += p[0].a;
    printf("both %d%d%d %d\n", p.gets, p.sets, p.refs, p.items[0].b);
    p[0].change();
    printf("method %d%d%d %d\n", p.gets, p.sets, p.refs, p.items[0].a);

    // Without a `set` the `ref` does its work.
    Counters c = {};
    c[0] = 3;
    c[0] += 3;
    add(c[0]);
    printf("no set %d%d %d\n", c.gets, c.refs, c.items[0]);
    fill(c[0]);
    printf("no set %d%d %d\n", c.gets, c.refs, look(c[0]));

    // Without a `get` the `ref` reads too.
    Stored s = {};
    s[1] = 3;
    s[1] += 3;
    add(s[1]);
    printf("no get %d%d %d\n", s.sets, s.refs, s[1]);

    // An index can change what the accessor reads.
    Row r = {};
    int v = r[next(r[0])];
    printf("index %d %d\n", v, r.items[0]);

    // What is written into the value of a property goes back through its `set`.
    Holder h = {};
    h.row[0] = 5;
    printf("back %d %d\n", h.inner.items[0], h.sets);
    h.row[1] += 3;
    add(h.row[1]);
    printf("back %d %d\n", h.inner.items[1], h.sets);
}
