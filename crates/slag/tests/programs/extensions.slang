interface IFoo { int foo(); }
interface IBar { int bar(); }
extension<T : IFoo> T : IBar { int bar() { return foo() + 1; } }
extension<T : IBar> T : IFoo { int foo() { return bar() + 10; } }
struct OnlyFoo : IFoo { int foo() { return 1; } }
struct OnlyBar : IBar { int bar() { return 2; } }
struct Neither { int x; }
int both<T : IFoo & IBar>(T t) { return t.foo() * 100 + t.bar(); }
void main()
{
    OnlyFoo f;
    OnlyBar b;
    printf("%d %d\n", both(f), both(b));
}
