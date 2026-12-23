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

// The compiler calculates with values of these parameters, which it does with integers only.
int real<let N : float>() { return 1; }
struct Reals<let each N : float> { int x; }
int of_type<T, let N : T>() { return 1; }

// A tuple stands for its numbers here, so they have to be known.
int digits<let each D : int>() { int all = 0; expand all = all * 10 + each D; return all; }
int run_time(int n) { return digits<(1, n)>(); }
int no_number() { return digits<(1, 2), "a">(); }
