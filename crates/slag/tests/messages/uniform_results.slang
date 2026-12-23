// The host sets these parameters, and nobody reads what a shader writes to them.

RWStructuredBuffer<float4> results;

[shader("compute")] [numthreads(1, 1, 1)]
void counts(uniform inout float4 sum, out uint count) { sum += 1; count = 1; results[0] = sum; }

// A resource stays the same, and only its memory changes.
[shader("compute")] [numthreads(1, 1, 1)]
void fills(inout RWStructuredBuffer<float4> list) { list[0] = 1; }

[shader("raygeneration")] void starts(out float3 color) { color = 1; }
