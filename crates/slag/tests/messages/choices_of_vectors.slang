// `?:` with a vector chooses for each component, and computes both sides for it.
float3 limited(float3 a) { return a > 1.0 ? float3(1.0) : a; }
[Differentiable] float3 smooth(float3 a) { return a > 1.0 ? float3(1.0) : a; }
float3 meant(float3 a) { return select(a > 1.0, float3(1.0), a); }
struct Light { float power; }
float2 shorter(bool3 c) { return c ? float2(1) : float2(2); }
Light whole(bool3 c, Light a, Light b) { return (c) ? a : b; }
float2x2 matrices(bool2 c, float2x2 a, float2x2 b) { return c ? a : b; }
float2x2 numbers(float2x2 a) { return a > 1.0 ? 1.0 : 2.0; }
float2x2 fitting(float2x2 a) { return a > 1.0 ? a : 1.0; }
// One component is one `bool` for everything else.
float2 one(bool1 c) { return c ? float2(1) : float2(2); }
