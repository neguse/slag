// A choice, a comma and a lambda that only give a type stand for this type.
struct Point { int x; int y; static const int size = 9; static int twice(int n) { return n * 2; } }

T made<T : IInteger>(bool c) { return (c ? T : T)(7); }
int counted(inout int n) { n += 1; return n; }

void main()
{
    int n = 5;
    Point p = (n > 3 ? Point : Point)(n, 6);
    float4 f = (float4, float4)(float3(1, 2, 3), 4);
    int i = int((() => uint)()(3.5));
    printf("%d %d %f %d %d\n", p.x, p.y, f.w, i, made<int>(true));
    // What stands before the comma does not run.
    Point q = (counted(n), Point)(n, 8);
    printf("%d %d %d %d %d\n", q.x, q.y, n, (n, Point).size, (n, Point).twice(4));
    // A comma between values still runs both.
    int last = (counted(n), n + 1);
    printf("%d %d %d\n", last, n, (() => n)());
}
