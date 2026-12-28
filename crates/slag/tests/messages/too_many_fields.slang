// targets: spirv
struct Point { bool isSet; float3 at; int count; };
struct Pair<T> { T first; T second; };
typealias Few = Pair<Pair<Pair<Pair<Point>>>>;
typealias Some = Pair<Pair<Pair<Pair<Few>>>>;
typealias Many = Pair<Pair<Pair<Pair<Some>>>>;
RWStructuredBuffer<Many> points;

#define FOUR(x) x x x x
#define COPY points[id.x] = points[id.y];

[shader("compute")]
[numthreads(1, 1, 1)]
void copy(uint3 id : SV_DispatchThreadID)
{
    FOUR(FOUR(FOUR(FOUR(COPY))))
}
