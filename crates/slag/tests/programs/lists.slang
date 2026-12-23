// A list gives a struct its fields as a call would. Only a list that does not fit is read value by value.

struct Point { float3 at; float size; };
struct Pair { float a; float3 b; };
struct Table { float2x2 m; float c; };
struct Row { int first[2]; float3 b; int c; };
struct Outer { Point p; int c; };
struct Two { Point p; Point q; };
struct Many { Point p[2]; int c; };
struct Start { float2 a = float2(1, 2); int b; float2 c = 3; };
struct Base { float2 a; int k = 7; };
struct Derived : Base { float2 b; int c; };
struct Mixed { float2 a; bool b; int64_t c; half d; };
struct Of<T> { vector<T, 2> a; T b; };
struct Maybe { Optional<int> a; float2 b; };
enum Color { Red, Green = 5 };
struct Colored { int2 a; Color c; int d; };

void show(Point p) { printf("%f %f %f, %f\n", p.at.x, p.at.y, p.at.z, p.size); }
void show(Pair p) { printf("%f, %f %f %f\n", p.a, p.b.x, p.b.y, p.b.z); }
void show(Table t) { printf("%f %f %f %f, %f\n", t.m[0][0], t.m[0][1], t.m[1][0], t.m[1][1], t.c); }
void show(Row r) { printf("%d %d, %f %f %f, %d\n", r.first[0], r.first[1], r.b.x, r.b.y, r.b.z, r.c); }
void show(Outer o) { show(o.p); printf("  %d\n", o.c); }
void show(Two t) { show(t.p); show(t.q); }
void show(Many m) { show(m.p[0]); show(m.p[1]); printf("  %d\n", m.c); }
void show(Start s) { printf("%f %f, %d, %f %f\n", s.a.x, s.a.y, s.b, s.c.x, s.c.y); }
void show(Derived d) { printf("%f %f, %d, %f %f, %d\n", d.a.x, d.a.y, d.k, d.b.x, d.b.y, d.c); }
void show(Mixed m) { printf("%f %f, %d, %d, %f\n", m.a.x, m.a.y, m.b ? 1 : 0, int(m.c), float(m.d)); }
void show(Of<int> o) { printf("%d %d, %d\n", o.a.x, o.a.y, o.b); }
void show(Maybe m) { printf("%d, %f %f\n", m.a.hasValue ? m.a.value : -1, m.b.x, m.b.y); }
void show(Colored c) { printf("%d %d, %d, %d\n", c.a.x, c.a.y, int(c.c), c.d); }

Point make(float x) { return { x, 2 }; }

void main()
{
    printf("as a call\n");
    Point p1 = { 5, 1 }; show(p1);
    Point p2 = { 5 }; show(p2);
    Point p3 = { float3(1, 2, 3), 4 }; show(p3);
    Pair q1 = { 5, 1 }; show(q1);
    Table t1 = { 1, 2 }; show(t1);
    Colored c1 = { 1, Color.Green, 3 }; show(c1);
    Of<int> o1 = { 1, 2 }; show(o1);
    Mixed m1 = { 1, true, 3, 4 }; show(m1);
    Start s1 = { 8, 9 }; show(s1);
    Derived d1 = { 1, 2, 3 }; show(d1);
    Derived d2 = { float2(1, 2), 3, float2(4, 5), 6 }; show(d2);
    Maybe y1 = { 1, 2 }; show(y1);
    Maybe y2 = { none, 2 }; show(y2);
    show(make(1));
    show(Point(1, 2));

    printf("value by value\n");
    Point p4 = { 5, 6, 7, 1 }; show(p4);
    Point p5 = { 5, 6, 7 }; show(p5);
    Pair q2 = { 5, 1, 2 }; show(q2);
    Table t2 = { 1, 2, 3, 4, 5 }; show(t2);
    Row r1 = { 1, 2, 3, 4, 5, 6 }; show(r1);
    Row r2 = { 1, 2, 3, 4 }; show(r2);
    Colored c2 = { 1, 2, Color.Green, 3 }; show(c2);
    Of<int> o2 = { 1, 2, 3 }; show(o2);
    Start s2 = { 8, 9, 10, 11 }; show(s2);
    Outer u1 = { 1, 2 }; show(u1);
    Outer u2 = { 1, 2, 3, 4, 5 }; show(u2);

    printf("lists in lists\n");
    Outer u3 = { { 1, 2 }, 3 }; show(u3);
    Two w1 = { { 1, 2 }, { 3, 4 } }; show(w1);
    Two w2 = { { 1, 2 }, 3, 4 }; show(w2);
    Two w3 = { 1, 2 }; show(w3);
    Many n1 = { { { 1, 2 }, { 3, 4 } }, 5 }; show(n1);
    Many n2 = { { 1, 2, 3, 4 }, 5 }; show(n2);
    Point a1[2] = { { 1, 2 }, { 3, 4 } }; show(a1[0]); show(a1[1]);
    Point a2[2] = { 1, 2, 3 }; show(a2[0]); show(a2[1]);
}
