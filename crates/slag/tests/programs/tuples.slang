// Tuples and their elements, alone and several at once.
struct Holder { int x; Tuple<int, float, int3> t; }
void change(inout Tuple<int, float> t) { t._0 = t._0 + 1; t._1 *= 3; }
Tuple<float, int> turned(Tuple<int, float> t) { return t._1_0; }
static int calls;
int next() { return calls++; }
void main()
{
    calls = 0;
    Holder p;
    p.x = 1;
    p.t = makeTuple(1, 2.5, int3(4, 5, 6));
    // Several elements can be set at once, in any order.
    p.t._2_0 = makeTuple(int3(7, 8, 9), 10);
    printf("%d %g %d\n", p.t._0, p.t._1, p.t._2.y);
    let q = p.t._2_0_1;
    printf("%d %d %g\n", q._0.z, q._1, q._2);
    p.t._1_0._1 = 77;
    p.t._2_1._0.y = 88;
    printf("%d %g %d\n", p.t._0, p.t._1, p.t._2.y);
    var r = p.t._0_1;
    change(r);
    printf("%d %g\n", r._0, r._1);
    printf("%g %d\n", turned(r)._0, turned(r)._1);
    // What the element belongs to is computed once.
    Tuple<int, float> list[3] = { makeTuple(1, 1.0), makeTuple(2, 2.0), makeTuple(3, 3.0) };
    list[next()]._1_0 = makeTuple(0.5, 9);
    printf("%d %g %d %d\n", list[0]._0, list[0]._1, list[1]._0, calls);
}
