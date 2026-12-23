float area(float width, float height) { return width * height; }
int pick(int a, float b) { return 1; }
int pick(float a, int b) { return 2; }
void change(inout int x) { x += 1; }
struct Counter { int n; [mutating] void add() { n++; } int get() { return n; } }
T larger<T : IComparable>(T a, T b) { return a.lessThan(b) ? b : a; }
struct Plain { int x; }
int first<T, U>(T a, U b) { return 1; }
int count<T, each U>(T a, expand each U b) { return countof(U); }
int counts<each T, each U>(expand each T a, expand each U b) { return countof(T) * 10 + countof(U); }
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
    first<int, float, int>(1, 2.0);
    area<int>(1, 2);
    pick<int>(1, 2);
    count<int, float>(1, 2, 3);
    count<int, float, float>(1, 2);
    counts<int, int, float>(1, 2, 3);
    -a;
}
