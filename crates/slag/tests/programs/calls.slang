// Which function a call means, and how arguments come back.
int f(int x) { return 1; }
int f(uint x) { return 2; }
int f(float x) { return 3; }
int g(float x) { return 4; }
int g<T>(T x) { return 5; }
int h<T>(T x) { return 6; }
int h<T : IFloat>(T x) { return 7; }
namespace outer { int f(int x) { return 8; } namespace inner { int k() { return f(1); } } }
void split(float x, out int whole, out float part) { whole = int(x); part = x - whole; }
void swap(inout int a, inout int b) { int t = a; a = b; b = t; }
int plus(int a, int b = 10) { return a + b; }
void main()
{
    half s = half(1);
    printf("%d %d %d %d\n", f(1), f(1u), f(1.0), f(s));
    printf("%d %d %d %d\n", g(1.0), g(1), h(1), h(1.0));
    printf("%d %d\n", outer::f(1), outer.inner.k());
    int whole; float part;
    split(2.75, whole, part);
    printf("%d %g\n", whole, part);
    int v[2] = { 1, 2 };
    swap(v[0], v[1]);
    int2 w = int2(3, 4);
    swap(w.x, w.y);
    printf("%d %d %d %d\n", v[0], v[1], w.x, w.y);
    printf("%d %d\n", plus(1), plus(1, 2));
}
