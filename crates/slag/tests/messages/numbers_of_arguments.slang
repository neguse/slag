// How many arguments a call has is wrong in another way when only the arguments say what a generic function is.
struct Holder<T> { T v; __init(T x) { v = x; } }
T same<T>(T a) { return a; }
interface IMade
{
    __init(int x);
    static int make(int x);
    int get(int i);
    int turn<U>(U u);
}
int calls<T : IMade>(T t)
{
    let a = Holder<int>(1, 2);
    let b = same(1, 2);
    let c = same<int>(1, 2);
    int d = T.make(1, 2);
    int e = t.get(1, 2);
    int f = t.turn(1, 2);
    int g = t.turn<int>(1, 2);
    T h = T(1, 2);
    return t.get();
}
void main() { }
