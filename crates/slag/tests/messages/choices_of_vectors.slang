// `?:` with a vector chooses for each component, and computes both sides for it.
float3 limited(float3 a) { return a > 1.0 ? float3(1.0) : a; }
[Differentiable] float3 smooth(float3 a) { return a > 1.0 ? float3(1.0) : a; }
float3 meant(float3 a) { return select(a > 1.0, float3(1.0), a); }
