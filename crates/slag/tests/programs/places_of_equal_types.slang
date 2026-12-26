// Two types that a constraint calls equal: a place of the one is a place of the other one too, for whatever writes to it.
struct Writer<T : IFloat>
{
    T s;
    void operator()(out T.Differential to, T.Differential d) { to = T.Differential.dadd(d, d); }
    static void set(out T.Differential to, T.Differential d) { to = d; }
}
void put<T : IFloat>(out T.Differential to, T d) { to = T.Differential.dzero(); }
void change<T : IFloat>(inout T.Differential to) { to = T.Differential.dadd(to, to); }
T written<T : IFloat>(Writer<T> w, T.Differential x, T y) where T.Differential == T
{
    T.Differential a;
    T b;
    T ten = T(10);
    w(a, x);
    w(b, x);
    T sum = T(a) + b;
    w(a, y);
    w(b, y);
    sum = sum * ten + T(a) + b;
    Writer<T>.set(a, x);
    Writer<T>.set(b, y);
    sum = sum * ten + T(a) - b;
    change<T>(a);
    change<T>(b);
    sum = sum * ten + T(a) - b;
    put<T>(a, x);
    put(b, y);
    return sum * ten + T(a) + b;
}

void main()
{
    printf("%f\n", written(Writer<float>(1.0), 3.0, 2.0));
}
