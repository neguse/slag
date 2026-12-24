// Operands are evaluated from left to right.
// The object of a subscript is a place, so the accessor sees what an index has changed there.
struct Row
{
    int items[2];
    __subscript(int i) -> int { get { return items[i]; } }
    int at(int i) { return items[i]; }
    [mutating] int take(int i) { items[1] += 5; return items[i]; }
    int whole(Row r) { return items[0] * 10 + r.items[0]; }
    property int first { get { return items[0]; } }
}
struct Around { Row r; Row rows[2]; int n; Row get() { return r; } property Row p { get { return r; } } }
interface IRow { int at(int i); __subscript(int i) -> int { get; } }
struct Other : IRow { int items[2]; int at(int i) { return items[i]; } __subscript(int i) -> int { get { return items[i]; } } }
int next(inout int n) { n += 1; return n - 1; }
int first(Row r, int i) { return r.items[i]; }
int second(int i, Row r) { return r.items[i]; }
int plus(int a, int b) { return a * 10 + b; }
Row changed(inout Row r) { r.items[0] = 9; return r; }
int through<T : IRow>(inout T t, inout int n) { return t.at(next(n)) * 10 + t[next(n)]; }
extension int { int with(int o) { return this * 10 + o; } }
void main()
{
    Row r = {};
    printf("subscript %d\n", r[next(r.items[0])]);
    r = {};
    printf("method %d\n", r.at(next(r.items[0])));
    r = {};
    printf("mutating %d\n", r.take(next(r.items[0])));
    r = {};
    printf("array %d\n", r.items[next(r.items[0])]);
    r = {};
    printf("argument first %d\n", first(r, next(r.items[0])));
    r = {};
    printf("argument second %d\n", second(next(r.items[0]), r));
    r = {};
    printf("method whole %d\n", r.whole(changed(r)));
    int x = 1;
    printf("scalars %d\n", plus(x, next(x)));
    x = 1;
    printf("operator %d\n", x * 10 + next(x));
    x = 1;
    printf("operator back %d\n", next(x) * 10 + x);
    x = 1;
    printf("extension %d\n", x.with(next(x)));
    int4 v = {0, 5, 6, 7};
    printf("vector %d\n", v[next(v.x)]);
    v = {0, 5, 6, 7};
    printf("vector make %d\n", int2(v.x, next(v.x)).x);
    Around p = {};
    printf("field %d\n", p.r[next(p.r.items[0])]);
    p = {};
    printf("field method %d\n", p.r.at(next(p.r.items[0])));
    p = {};
    printf("element %d\n", p.rows[p.n][next(p.rows[0].items[0])]);
    p = {};
    printf("result %d\n", p.get()[next(p.r.items[0])]);
    p = {};
    printf("property %d\n", p.p[next(p.r.items[0])]);
    p = {};
    printf("property method %d\n", p.p.at(next(p.r.items[0])));
    Other o = {};
    printf("interface %d\n", o.at(next(o.items[0])));
    o = { { 1, 2 } };
    int n = 0;
    printf("generic %d\n", through(o, n));
    x = 3;
    int y = x + (x = 5);
    printf("assign %d\n", y);
    x = 3;
    y = x + (x += 5) + x;
    printf("update %d\n", y);
    x = 3;
    y = x++ + x;
    printf("post %d\n", y);
    x = 3;
    y = x + x++;
    printf("post back %d\n", y);
    x = 3;
    int z[3] = { x, x++, x };
    printf("list %d %d %d\n", z[0], z[1], z[2]);
    r = {};
    r.items[next(r.items[0])] = r.items[0] + 4;
    printf("place %d %d\n", r.items[0], r.items[1]);
    x = 1;
    printf("select %d\n", (x == 1 ? x : 0) * 10 + next(x));
}
