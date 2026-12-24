// Names of types and constants inside of blocks, and lists that fill values.
interface IGet { int get(); }
int read<T : IGet>(T t) { return t.get(); }

int blocks()
{
    int sum = 0;
    static const int N = 2;
    {
        static const int N = 3;
        typedef int A;
        struct H : IGet { A x[N]; int get() { return x[N - 1]; } };
        H h;
        h.x[2] = 30;
        sum += read(h);
        {
            typedef float A;
            struct H : IGet { A y; Other z; int get() { return int(y) + z.k; } };
            struct Other { int k; };
            H inner;
            inner.y = 100;
            inner.z.k = N;
            sum += read(inner);
        }
    }
    {
        struct H : IGet { int x[N]; int get() { return x[N - 1]; } };
        H h;
        h.x[1] = 1000;
        sum += read(h);
        let inside = (int q) => { typedef H M; M m; m.x[1] = q; return read(m); };
        sum += inside(10000);
    }
    return sum + N;
}

struct Plain { int a; float b; }
extension Plain { __init(int a) { this.a = a; this.b = 9; } }
struct Own { int a; __init() { a = 7; } }
struct Nested { Plain plain; Own own; int last[2]; }

void main()
{
    printf("%d\n", blocks());
    // A constructor from an extension does not take the place of the zeros.
    Plain zeros = {};
    printf("%d %f\n", zeros.a, zeros.b);
    Own own = {};
    printf("%d\n", own.a);
    Nested nested = { { 1, 2.5 }, {}, { 3 } };
    printf("%d %f %d %d %d\n", nested.plain.a, nested.plain.b, nested.own.a, nested.last[0], nested.last[1]);
}
