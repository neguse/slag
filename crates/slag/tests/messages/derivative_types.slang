// Mistakes in types that say how their derivatives are kept.
struct Change : IDifferentiable
{
    typealias Differential = Change;
    float dx;
    float2 dy;
}
struct Place : IDifferentiable
{
    typealias Differential = Change;
    [DerivativeMember(Change.dz)] float x;
    [DerivativeMember(Change.dx)] float2 y;
    [DerivativeMember(Change.dx)] int count;
    float z;
    no_diff float w;
}
struct Lonely { [DerivativeMember(Change.dx)] float x; }
[DerivativeMember(Change.dx)] static float outside;

// Only what is made for 'float' and the like is its own derivative.
struct Pair<T : __BuiltinFloatingPointType> : IDifferentiable
{
    typealias Differential = Pair<T>;
    T a;
}

struct Half : IDifferentiable { typealias Differential = float; }
struct Chain : IDifferentiable { typealias Differential = Place; [DerivativeMember(Place.z)] float x; }

struct Sum : IDifferentiable
{
    typealias Differential = Sum;
    float x;
    static Sum dzero() { return {}; }
}

struct Base : IDifferentiable { float a; }
struct Derived : Base, IDifferentiable { float b; }

// `extern` repeats a variable of the type to say where its derivative is.
struct Plain { float a; float b; }
extension Plain : IDifferentiable
{
    typealias Differential = Plain;
    [DerivativeMember(Plain.a)] extern float a;
    [DerivativeMember(Plain.b)] extern int b;
    [DerivativeMember(Plain.a)] extern float c;
}
extension Plain
{
    extern float b;
}

// The zero of a class would have to be an object.
class Holder : IDifferentiable { float value; }
// Here nothing has a derivative, so there is nothing to hold.
class Marked : IDifferentiable { no_diff float value; int count; }
interface INamed { int name(); }
class Case : INamed { float value; int name() { return 1; } }
extension Case : IDifferentiable { }

// The derivative of a parameter is made from all of its parts, and here they never end.
struct Grown<each T> { Grown<T, int> next; }
void unused(Grown<int> value) { }
[Differentiable] void grows(Grown<int> value) { }

void main() { }
