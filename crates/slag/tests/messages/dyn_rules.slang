#language slang 2026
// The rules for interfaces with `dyn`.
interface IOpen { int get(); }
dyn interface IGeneric<T> { T get(); }
dyn interface IBase { int get(); }
dyn interface IDerived : IOpen { }
dyn interface IMembers
{
    associatedtype Item;
    This make();
    int pick<T>(T t);
    [mutating] void change();
    [ForwardDifferentiable] float slope(float x);
    [Differentiable] float both(float x);
}
dyn interface ISized { int get(); }

struct Fits : IBase { int x; int get() { return x; } }
struct Texture : IBase { Texture2D t; int get() { return 0; } }

int use(IBase b) { return b.get(); }
int misuse(IOpen o)
{
    dyn IOpen other = o;
    IBase empty = {};
    return use(empty);
}
