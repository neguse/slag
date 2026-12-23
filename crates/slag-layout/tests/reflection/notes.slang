[__AttributeUsage(_AttributeTargets.Var)] [__AttributeUsage(_AttributeTargets.Struct)] [__AttributeUsage(_AttributeTargets.Function)] [__AttributeUsage(_AttributeTargets.Param)]
struct TagAttribute { float x; int n; string text; }
struct Base { int count = 3; }
[Tag(0.1, 1, "a\"b")] struct Derived : Base { [Tag(1e-7, -2, "tab\t")] float2 size; Base* next; }
[Tag(100000000000.0, 7, "é")] ConstantBuffer<Derived> values;
shared SamplerState common;
[vk::constant_id(4)] const int quality = 2;
RWStructuredBuffer<uint> result;
[shader("compute")] [numthreads(1, 1, 1)] [Tag(2.5, 0, "")] void main([Tag(3.0, 0, "")] uniform int step = 5) { result[0] = getStringHash("hello") + getStringHash("é"); }
