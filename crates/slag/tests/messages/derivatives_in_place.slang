// The body of these functions stands in the place of their calls before anybody asks for derivatives.
float square(float x) { return x * x; }
struct Plain { float a; }
[__unsafeForceInlineEarly] float around(float x) { return square(x) + 1; }
[__unsafeForceInlineEarly] float twice(float x) { return around(x); }
[__unsafeForceInlineEarly] float stored(float x) { Plain p; p.a = x; return p.a; }
[__unsafeForceInlineEarly] void both(float x, out float y, out float z) { y = x; z = square(x); }
[__unsafeForceInlineEarly] T product<T : IArithmetic>(T a, T b) { return a * b; }

[Differentiable] float a(float x) { return around(x); }
[Differentiable] float b(float x) { return twice(x); }
[Differentiable] float c(float x) { return stored(x); }
[Differentiable] float d(float x) { float y; float z; both(x, y, z); return y; }
[Differentiable] float e(float x) { float y; float z; both(x, y, z); return z; }
[Differentiable] float f(float x) { return around(2) * x; }

// Nobody knows whether the operators of an unknown type have a derivative.
[Differentiable] T g<T : IArithmetic>(T x) where T : IDifferentiable { return product(x, x); }
[Differentiable] T h<T : IArithmetic>(T x) where T : IDifferentiable { return x * x; }
[Differentiable] float i(float x) { return product(x, x); }

// The bits of a number in another type have no derivative.
[Differentiable] half2 j(float x) { return bit_cast<half2>(x); }
[Differentiable] float k(float x) { return bit_cast<float>(x); }

// What gives nothing with a derivative loses none.
no_diff float unwanted(float x) { return x * x; }
[Differentiable] float l(float x) { return unwanted(x); }
[Differentiable] float m(float x) { float y = x; unused(y); return y; }
