// Generic functions that call themselves with other arguments until a condition on the arguments ends it.
interface I { static int depth(); }
struct Z : I { static int depth() { return 0; } }
struct S<T : I> : I { static int depth() { return 1 + T.depth(); } }
int down<T : I, let n : int>() { return n > 0 ? down<S<T>, n - 1>() : T.depth(); }
int factorial<let n : int>()
{
    if (n <= 1) return 1;
    return n * factorial<n - 1>();
}
bool any<let n : int>(int x) { return n > 0 && (x == n || any<n - 1>(x)); }
bool all<let n : int>(int x) { return n <= 0 || (x > n && all<n - 1>(x)); }
int loop<let n : int>()
{
    int sum = 0;
    while (n > 0)
    {
        sum += n + loop<n - 1>();
        break;
    }
    return sum;
}
int pick<let n : int>(bool c)
{
    if (c)
    {
        if (n <= 1) return 1;
    }
    else if (n <= 1)
        return 2;
    return n * pick<n - 1>(c);
}
int cases<let n : int>()
{
    switch (n % 4)
    {
    case 0: return 100;
    case 1: return 1 + cases<n - 1>();
    default: return 10 + cases<n - 1>();
    }
}
void main()
{
    printf("%d %d\n", down<Z, 2>(), S<S<S<Z>>>.depth());
    printf("%d %d\n", factorial<5>(), factorial<1>());
    printf("%d %d %d %d\n", any<4>(3), any<4>(5), all<4>(3), all<4>(5));
    printf("%d %d %d %d\n", loop<4>(), pick<4>(true), pick<4>(false), cases<7>());
}
