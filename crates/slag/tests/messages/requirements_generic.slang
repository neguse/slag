// Functions with generic parameters that cannot do what an interface asks for.
interface ISize { int size(); }
interface ICount : ISize { int count(); }
interface IBox
{
    int one<T : ISize>(T x);
    int second<T : ISize, U : ISize>(T x, U y);
    int with_number<T : ISize>(T x);
    int without_type<T : ISize>(T x);
    int free<T>(T x);
    int plain(int x);
    T same<T : ISize>(T x, int n);
    int allowed<T : ICount>(T x);
}
struct Box : IBox
{
    int one<T : ICount>(T x) { return x.count(); }
    int second<T : ISize, U : ICount>(T x, U y) { return y.count(); }
    int with_number<T : ISize, let N : int>(T x) { return N; }
    int without_type<let N : int>(int x) { return N; }
    int free<T : ISize>(T x) { return x.size(); }
    int plain<T : ISize>(T x) { return x.size(); }
    T same<T : ISize>(T x, T n) { return x; }
    int allowed<T : ISize>(T x) { return x.size(); }
}
