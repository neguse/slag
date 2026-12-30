// What `no_diff` changes, and what a function without a derivative does to the derivative of a variable that it changes.
// Each line has the value at 0.5, and the derivative forward and backward.
#define SHOW(F) { let a = fwd_diff(F)(diffPair(0.5, 1)); var b = diffPair(0.5); bwd_diff(F)(b, 1); show(#F, a.p, a.d, b.d); }
void show(NativeString name, float value, float forward, float backward) { printf("%s: %.3f %.3f %.3f\n", name, value, forward, backward); }

float plain(float x) { return x * x; }
[Differentiable] float square(float x) { return x * x; }
[TreatAsDifferentiable] float treated(float x) { return x * x; }
[Differentiable] T generic<T : __BuiltinFloatingPointType>(T x) { return x * x; }
[Differentiable] float2 two(float x) { return float2(x * x, 1); }
void triple(inout float x) { x = 3 * x; }
void triple_in_place(__ref float x) { x = 3 * x; }
void three(out float x) { x = 3; }
struct Pair : IDifferentiable
{
    float a;
    float b[2];
    no_diff float c;
    [Differentiable] __init(float x) { a = x * x; b = { x * x, 1 }; c = 2; }
    [Differentiable] float at(float x) { return a * x; }
    float plain_at(float x) { return a * x; }
    [mutating] void change() { a = 3 * a; }
    __subscript(int i) -> float { [Differentiable] get { return a * i; } }
}
interface IShape { [Differentiable] float marked(float x); float unmarked(float x); }
struct Shape : IShape
{
    [Differentiable] float marked(float x) { return x * x; }
    [Differentiable] float unmarked(float x) { return x * x; }
}
[Differentiable] float by_marked<T : IShape>(T shape, float x) { return x * no_diff shape.marked(x); }
[Differentiable] float by_unmarked<T : IShape>(T shape, float x) { return x * no_diff shape.unmarked(x); }
[Differentiable] float by_value(functype(float) -> float f, float x) { return x * no_diff f(x); }

// The mark says that no derivative is wanted from functions without one, and takes none away from anything else.
[Differentiable] float of_function(float x) { return x * no_diff square(x); }
[Differentiable] float of_library_function(float x) { return x * no_diff exp(x); }
[Differentiable] float of_generic_function(float x) { return x * no_diff generic(x); }
[Differentiable] float of_method(float x) { let p = Pair(x); return x * no_diff p.at(x); }
[Differentiable] float of_constructor(float x) { let p = no_diff Pair(x); return x * p.a; }
[Differentiable] float of_own_subscript(float x) { let p = Pair(x); return x * no_diff p[1]; }
[Differentiable] float of_requirement(float x) { return by_marked(Shape(), x); }
[Differentiable] float of_choice(float x) { return x * no_diff (x > 0 ? x * x : x); }
[Differentiable] float of_conversion(float x) { return x * no_diff float(double(x) * double(x)); }
[Differentiable] float of_part_of_result(float x) { return x * no_diff two(x)[0]; }
[Differentiable] float of_part_of_value(float x) { let v = float2(x * x, 1); return x * no_diff v[0]; }
[Differentiable] float at_start(float x) { float y; no_diff y = square(x); return x * y; }

// These have none.
[Differentiable] float of_plain(float x) { return x * no_diff plain(x); }
[Differentiable] float of_treated(float x) { return x * no_diff treated(x); }
[Differentiable] float of_plain_method(float x) { let p = Pair(x); return x * no_diff p.plain_at(x); }
[Differentiable] float of_smoothstep(float x) { return x * no_diff smoothstep(-2, 1.5, x); }
[Differentiable] float of_bits(float x) { return x * no_diff asfloat(asuint(x * x)); }
[Differentiable] float of_part_of_variable(float x) { float v[2] = { x * x, 1 }; return x * no_diff v[0]; }
[Differentiable] float of_part_of_field(float x) { Pair p = Pair(x); return x * no_diff p.b[0]; }
[Differentiable] float of_unmarked_requirement(float x) { return by_unmarked(Shape(), x); }
[Differentiable] float of_function_value(float x) { return by_value(square, x); }

// Nobody has to say so where the result goes into a list.
[ForceInline] float inlined(float x) { return smoothstep(-2, 1.5, x); }
[Differentiable] float into_list(float x) { float v[2]; v[0] = plain(x); v[1] = floor(x); return x * v[0] + v[1]; }
[Differentiable] float into_list_in_place(float x) { float v[1]; v[0] = inlined(x); return x * v[0]; }

// The variable keeps the derivative that it had, and what is new in it has none.
[Differentiable] float changed(float x) { float y = x * x; triple(y); return x * y; }
[Differentiable] float changed_by_reference(float x) { float y = x * x; triple_in_place(y); return x * y; }
[Differentiable] float changed_element(float x) { float y[2] = { x * x, 1 }; triple(y[int(x)]); return x * y[0]; }
[Differentiable] float changed_field(float x) { Pair p = Pair(x); triple(p.a); triple(p.c); return x * p.a + p.c; }
[Differentiable] float changed_by_method(float x) { Pair p = Pair(x); p.change(); return x * p.a; }
[Differentiable] float changed_often(float x) { float y = x; [MaxIters(3)] for (int i = 0; i < 3; i++) { triple(y); y *= x; } return y; }
[Differentiable] float replaced(float x) { float y = x * x; three(y); return x * y; }
[Differentiable] float replaced_by_library(float x) { float y = 3 * x; float z = no_diff modf(x + 1, y); return x * (y + z); }

void main()
{
    SHOW(of_function) SHOW(of_library_function) SHOW(of_generic_function) SHOW(of_method) SHOW(of_constructor) SHOW(of_own_subscript)
    SHOW(of_requirement) SHOW(of_choice) SHOW(of_conversion) SHOW(of_part_of_result) SHOW(of_part_of_value) SHOW(at_start)
    SHOW(of_plain) SHOW(of_treated) SHOW(of_plain_method) SHOW(of_smoothstep) SHOW(of_bits) SHOW(of_part_of_variable) SHOW(of_part_of_field)
    SHOW(of_unmarked_requirement) SHOW(of_function_value)
    SHOW(into_list) SHOW(into_list_in_place)
    SHOW(changed) SHOW(changed_by_reference) SHOW(changed_element) SHOW(changed_field) SHOW(changed_by_method) SHOW(changed_often)
    SHOW(replaced) SHOW(replaced_by_library)
}
