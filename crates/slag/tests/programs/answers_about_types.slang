// What a function asks about its types is known when it is made for them, also when several answers are put together.
// The side of a branch that is never taken does not have to make sense, and a function that it calls is not needed.

struct Own { float v; }
struct Wrap<T> { T v; }

int kind<T>(T x)
{
    if (__isFloatingPoint<T>() || __isInt<T>())
        return 1;
    if (!__isBool<T>())
        return 2;
    return 3;
}

// Each call wraps the type once more, so only the first condition ends this.
int depth<T, let N : int>(T x)
{
    if (N <= 0 || __isBool<T>())
        return N;
    Wrap<T> w = { x };
    return depth<Wrap<T>, N - 1>(w) + 10;
}

int halves<T, let N : int>(T x)
{
    return __isFloatingPoint<T>() && N > 1 ? halves<T, N / 2>(x) + 1 : 0;
}

void main()
{
    printf("%d %d %d %d\n", kind(1), kind(2.0), kind(Own(1)), kind(true));
    printf("%d %d\n", depth<int, 3>(1), depth<bool, 5>(true));
    printf("%d %d\n", halves<float, 16>(1), halves<int, 16>(1));
}
