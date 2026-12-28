// targets: dxil
struct Point { bool isSet; float3 at; int count; };
struct Pair<T> { T first; T second; };
typealias Few = Pair<Pair<Pair<Pair<Point>>>>;
typealias Some = Pair<Pair<Pair<Pair<Few>>>>;
typealias Many = Pair<Pair<Pair<Some>>>;
RWStructuredBuffer<int> result;

#define FOUR(x) x x x x
#define COPY points[id.x & 1] = points[id.y & 1];

[shader("compute")]
[numthreads(1, 1, 1)]
void copy(uint3 id : SV_DispatchThreadID)
{
    Many points[2];
    points[id.z & 1].first.first.first.first.first.first.first.first.first.first.first.count = 1;
    FOUR(FOUR(FOUR(FOUR(COPY))))
    result[0] = points[id.z].first.first.first.first.first.first.first.first.first.first.first.count;
}
