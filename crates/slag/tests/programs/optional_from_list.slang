interface ITerm { float at(float x); }
struct Mul : ITerm { float m; float at(float x) { return m * x; } }
struct Pow : ITerm { int n; float at(float x) { return pow(x, n); } }
struct P { int a; float b; }
struct Holds { Optional<P> o; int c = 3; }
void main()
{
    Optional<int> a = Optional<int>(3);
    Optional<P> p = Optional<P>({ 1, 2.5 });
    Optional<Tuple<ITerm, float>> t = Optional<Tuple<ITerm, float>>({ Mul(4.f), 0.5f });
    Optional<ITerm> i = Optional<ITerm>(Pow(2));
    printf("%d %f %f %f\n", a.value, p.value.b, t.value._0.at(3), i.value.at(3));
    typealias Term = Optional<Tuple<ITerm, float>>;
    Term[3] all = { Term({ Pow(3), 2 }), none, Term({ Mul(2), 1 }) };
    float r = 0;
    for (int k = 0; k < 3; k++) if (let x = all[k]) { var y = x; r = r * 10 + y._0.at(2) * y._1; }
    printf("%f\n", r);
    // A list inside of a list has the parts of the value that is there.
    Optional<P> whole = { { 1, 2.5 } };
    Optional<P> empty = { {} };
    Holds holds = { { {} } };
    Optional<P> absent = {};
    printf("%f %d %d %d %d\n", whole.value.b, int(empty.hasValue), int(holds.o.hasValue), holds.c, int(absent.hasValue));
}
