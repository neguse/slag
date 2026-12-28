interface IShape { float area(); }
struct Box : IShape { float2 size; float area() { return size.x * size.y; } }
struct Disc : IShape { float radius; float area() { return 3 * radius * radius; } }

interface IScale { T by<T : __BuiltinFloatingPointType>(T x); }
struct One : IScale { T by<T : __BuiltinFloatingPointType>(T x) { return x; } }
struct Two : IScale { T by<T : __BuiltinFloatingPointType>(T x) { return x + x; } }

IShape shape_of(uint i)
{
    if (i == 0) return Disc(2);
    return Box(float2(2, 3));
}
IScale scale_of(uint i)
{
    if (i == 0) return One();
    return Two();
}
float area_of(IShape shape) { return shape.area(); }

RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    result[0] = area_of(Box(result[1]));
    result[1] = shape_of(id.x).area();
    result[2] = scale_of(id.x).by(result[3]);
}
