#lang 2026
struct Fields<each T> { expand each T values; Tuple<expand each T> fine; }
struct Order<each T, U> { }
void change<each T>(inout expand each T a) { }
void two(int a, int b) { }
void pairs<each T>(expand each T a, expand each T b) { }
void uses<each T>(expand each T a, int b) where T == int
{
    each a;
    expand printf("%d\n", b);
    expand printf("%d\n", each b);
    expand each T kept = a;
    int n = countof(b);
    let sum = (each a) + 1;
    int c = a;
    two(expand each a);
}
[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    let t = makeTuple(1, 2);
    let u = makeTuple(1, 2, 3);
    pairs(1, 2, 3);
    two(expand each u);
    int x = expand each t;
    expand two(each u, each t);
    printf("%d\n", expand 1);
}
