#lang 2026

int sum<each T>(expand each T a) where T == int { int s = 0; expand s += (int)each a; return s; }

// The ends of a pack exist when a constraint says that there are elements, and this can be passed on.
int ends<each T>(expand each T a) where nonempty(T) where T == int { return __first(a) * 10 + __last(a); }
int first<let each D : int>() where nonempty(D) { return __first(D); }
int forward<let each D : int>() where nonempty(D) { return first<D>() + first<expand (each D) + 1>(); }

// What is left without them is a pack again, and an empty one stays empty.
int inside<each T>(expand each T a) where T == int { return sum(expand each __trimFirst(__trimLast(a))); }
int rest<let each D : int>() { return countof(__trimFirst(D)); }

interface IValue { int get(); static int number(); associatedtype Other; }
struct A : IValue { int x; int get() { return x; } static int number() { return 1; } typealias Other = int; }
struct B : IValue { float x; int get() { return int(x) * 10; } static int number() { return 2; } typealias Other = float; }
struct Holder<each T : IValue> where nonempty(T) { __first(T).Other other; __last(T) last; }
int both<each T : IValue>(expand each T a) where nonempty(T)
{
    typealias First = __first(T);
    First b = __first(a);
    __last(T) c = __last(a);
    return b.get() * 100 + c.get() * 10 + First.number();
}

// A constraint on the size.
int total<let N : int, each T>(expand each T a) where countof(T) == N where T == int { return sum(expand each a) * 10 + N; }
int pass<let N : int, each T>(expand each T a) where countof(T) == N where T == int { return total<N>(expand each a); }

// A type that depends on whether there are elements, and that ends when they are used up.
interface IList { __init(); int sum(); }
struct Nil : IList { __init() {} int sum() { return 0; } }
struct Cons<let Head : int, let each Tail : int> : IList
{
    int head;
    __packBranch(Tail, Nil, Cons<__first(Tail), __trimFirst(Tail)>) tail = {};
    __init() { head = Head; }
    int sum() { return head + tail.sum(); }
}

// Dimensions of tensors.
struct Tensor<T : IFloat, let each D : int>
{
    static void show() { expand printf("%d ", each D); printf("(%d)\n", countof(D)); }
    Tensor<T, __shapePermute(D, Order)> permute<let each Order : int>() { return {}; }
    Tensor<T, __shapeReduce(D, Axis)> reduce<let Axis : int>() { return {}; }
}
Tensor<T, __shapeConcat(X, Y, Axis)> concat<let Axis : int, T : IFloat, let each X : int, let each Y : int>(Tensor<T, X> a, Tensor<T, Y> b) { return {}; }
// A tuple of numbers that are known stands for them where a pack of values is asked for.
int digits<let each D : int>()
{
    int all = 0;
    expand all = all * 10 + each D;
    return all;
}
int around<let N : int, let each D : int>() { return digits<(1, D, N)>() + digits<__shapeSwap((N, 3), 0, 1)>(); }
Tensor<T, __shapeSwap(D, I, J)> swap<let I : int, let J : int, T : IFloat, let each D : int>(Tensor<T, D> a) { return {}; }
Tensor<T, __shapeConcat(D, (__first(D), 1), 1)> widen<T : IFloat, let each D : int>(Tensor<T, D> a) where nonempty(D) { return {}; }
void show<T : IFloat, let each D : int>(Tensor<T, D> a) { Tensor<T, D>::show(); }

// A requirement with a pack is fulfilled by a method that names each parameter, and the other way around.
interface ICall<each P> { int call(expand each P p); int plain(int a, float b); }
struct Named : ICall<int, float>
{
    int call(int a, float b) { return a + int(b); }
    int plain<each T>(expand each T a) { return countof(T); }
}
struct None : ICall<> { int call() { return 5; } int plain(int a, float b) { return a; } }
int use<T, each P>(T t, expand each P p) where T : ICall<P> { return t.call(expand each p) * 10 + t.plain(1, 2.0); }

void main()
{
    printf("%d\n", ends(1, 2, 3));
    printf("%d\n", ends(7));
    printf("%d %d\n", first<4, 5>(), forward<4, 5>());
    printf("%d %d %d\n", inside(1, 2, 3, 4), inside(1), inside());
    printf("%d %d %d\n", rest<1, 2, 3>(), rest<1>(), rest<>());
    A a = { 1 };
    B b = { 2.0 };
    printf("%d %d\n", both(a, b), both(b));
    Holder<B, A> h = { 1.5, a };
    printf("%g %d\n", h.other, h.last.x);
    printf("%d %d\n", total<3>(1, 2, 3), pass<2>(4, 5));
    Cons<1, 2, 3, 4> list = {};
    Cons<9> one = {};
    printf("%d %d\n", list.sum(), one.sum());
    Tensor<float, 2, 3> x = {};
    show(concat<0>(x, x));
    show(concat<1>(x, x).permute<1, 0>());
    show(swap<0, 1>(x).reduce<0>());
    show(widen(x));
    Named n = {};
    None m = {};
    printf("%d %d\n", use(n, 3, 4.0), use(m));
    printf("%d %d\n", __first((40, 50)), (__trimLast(makeTuple(1, 2, 3)))._1);
    printf("%d %d %d\n", digits<(2, 3)>(), digits<1, (2, (3, 4)), 5>(), digits<__trimFirst((7, 8, 9))>());
    printf("%d %d\n", digits<__shapeSwap((2, 3), 0, 1)>(), digits<9, __shapeReduce((2, 3), 1)>());
    let joined = __shapeConcat((2, 3), (2, 4), 1);
    Tuple<int, int> swapped = __shapeSwap((2, 3), 0, 1);
    printf("%d %d %d\n", joined._1, swapped._0, around<7, 2, 3>());
    Tensor<float, (4, 5)> y = {};
    show(y);
}
