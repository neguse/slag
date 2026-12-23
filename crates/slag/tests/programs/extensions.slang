interface IFoo { int foo(); }
interface IBar { int bar(); }
extension<T : IFoo> T : IBar { int bar() { return foo() + 1; } }
extension<T : IBar> T : IFoo { int foo() { return bar() + 10; } }
struct OnlyFoo : IFoo { int foo() { return 1; } }
struct OnlyBar : IBar { int bar() { return 2; } }
struct Neither { int x; }
int both<T : IFoo & IBar>(T t) { return t.foo() * 100 + t.bar(); }

// Each extension answers for another variant of the same interface.
interface IMeet<T> { associatedtype Child : IFoo; Child meet(T other); }
struct Cat : IFoo { int foo() { return 3; } }
struct Dog : IFoo { int foo() { return 4; } }
extension OnlyFoo : IMeet<Cat> { typedef Dog Child; Dog meet(Cat other) { return Dog(); } }
extension OnlyFoo : IMeet<Dog> { typedef Cat Child; Cat meet(Dog other) { return Cat(); } }
int meets<T, U : IMeet<T>>(U u, T t) { return u.meet(t).foo(); }

// Whether the extension fits depends on what the type says about its own associated type.
interface ISize { int size(); }
extension int : ISize { int size() { return 7; } }
extension<T : __EnumType> T : ISize where T.__Tag : ISize { int size() { return T.__Tag(0).size() + 1; } }
enum class Color : int { Red }
int sizeOf<T : ISize>(T t) { return t.size(); }

void main()
{
    OnlyFoo f;
    OnlyBar b;
    printf("%d %d\n", both(f), both(b));
    Cat c;
    Dog d;
    printf("%d %d %d %d\n", meets(f, c), meets(f, d), sizeOf(3), Color.Red.size());
}
