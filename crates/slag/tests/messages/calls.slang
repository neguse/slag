float area(float width, float height) { return width * height; }
int pick(int a, float b) { return 1; }
int pick(float a, int b) { return 2; }
void change(inout int x) { x += 1; }
struct Counter { int n; [mutating] void add() { n++; } int get() { return n; } }
T larger<T : IComparable>(T a, T b) { return a.lessThan(b) ? b : a; }
struct Plain { int x; }
void main()
{
    area(1);
    area(1, 2, 3);
    area("wide", 2);
    pick(1, 1);
    change(3);
    float f = 1; change(f);
    const Counter c = { 1 };
    c.add();
    Counter.get();
    Plain a, b;
    larger(a, b);
    larger(1, a);
    int n = 1; n(2);
    float3 v = float3(1, 2);
    main.x;
}
