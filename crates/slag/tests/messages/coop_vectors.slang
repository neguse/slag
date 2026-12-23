// Mistakes with cooperative vectors.

struct Point { float x; }

RWByteAddressBuffer bytes;
groupshared float3 rows[4];

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    let points = CoopVec<Point, 4>();
    let a = CoopVec<float, 4>(1.0);
    let b = CoopVec<float, 5>(1.0);
    let sum = a + b;
    float3 part = a.xyz;
    a.store(rows, 0);
    a[0] = 1.0;
}
