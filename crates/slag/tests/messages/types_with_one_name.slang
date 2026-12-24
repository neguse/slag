// Two types that look the same in a message, unless it says where they come from.
namespace near { struct Spot { int at; }; }
namespace far { struct Spot { int at; }; }
struct Box<T> { struct Lid { T t; }; }
void take(far.Spot s) { }
void change(inout far.Spot s) { }
void same<T, U>(T t, U u) where T == U { }
void both<T>(T a, T b) { }
void main()
{
    near.Spot a = { 1 };
    far.Spot b = a;
    take(a);
    change(a);
    same(a, b);
    both(a, b);
    Box<int>.Lid c = { 1 };
    Box<float>.Lid d = c;
    let e = a.at > 0 ? a : b;
}
