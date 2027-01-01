// A `bool` takes one byte in the size of a type whose fields are known, and four in that of one whose fields depend on generic arguments.
// Only the types of the fields decide, so a struct has one size, whether its own arguments are known where somebody asks or not.
struct Plain<T>
{
    int a;
    bool b;
    static int own() { return sizeof(This); }
    int ofValue() { return sizeof(this); }
}
struct Open<T> { T a; bool b; static int own() { return sizeof(This); } }
struct Holds<T> { Plain<T> plain; bool c; }
struct Below<T> : Plain<T> { bool c; }
struct Pack<each T> { int a; Tuple<bool> b; }
struct Flags<let N : int> { bool a[2]; bool b; }
struct Counted<let N : int> { bool a[N]; bool b; }

int plain<T>() { return sizeof(Plain<T>); }
int open<T>() { return sizeof(Open<T>); }
int holds<T>() { return sizeof(Holds<T>); }
int below<T>() { return sizeof(Below<T>); }
int many<T>() { return sizeof(Plain<T>[2]); }
int both<T>() { return sizeof(Tuple<Plain<T>, bool>); }
int maybe<T>() { return sizeof(Optional<Plain<T>>); }
int pack<each T>(T v) { return sizeof(Pack<expand each T>); }
int flags<let N : int>() { return sizeof(Flags<N>); }
int counted<let N : int>() { return sizeof(Counted<N>); }
int align<let N : int>() { return alignof(Flags<N>) * 10 + alignof(Counted<N>); }
int given<T>(Plain<T> v) { return sizeof(v); }
struct Number<let N : int> { static int get() { return N; } }
int argument<T>() { return Number<sizeof(Plain<T>)>.get(); }

void main()
{
    Plain<int> p = {};
    printf("%d %d %d\n", sizeof(Plain<int>), plain<int>(), plain<bool>());
    printf("%d %d %d\n", Plain<int>.own(), p.ofValue(), given(p));
    printf("%d %d %d\n", sizeof(Open<int>), open<int>(), Open<int>.own());
    printf("%d %d %d %d\n", sizeof(Holds<int>), holds<int>(), sizeof(Below<int>), below<int>());
    printf("%d %d %d\n", many<int>(), both<int>(), maybe<int>());
    printf("%d %d %d\n", pack(), pack(1), pack(1, 2, 3));
    printf("%d %d %d %d %d\n", sizeof(Flags<2>), flags<2>(), sizeof(Counted<2>), counted<2>(), align<2>());
    printf("%d\n", argument<int>());
}
