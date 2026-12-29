interface IShape { int area(); }
struct Square : IShape { int side; int area() { return side * side; } }
struct Path : IShape { int2 points[5]; int area() { return points[0].x; } }
[anyValueSize(40)]
interface ISolid { int volume(); }
struct Cube : ISolid { int sides[10]; int volume() { return sides[0]; } }

struct Held { int tag; IShape shape; }

RWStructuredBuffer<Held> all;
RWStructuredBuffer<ISolid> solids;
RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(int3 id : SV_DispatchThreadID)
{
    result[0] = sizeof(Held) * id.x;
    result[1] = sizeof(ISolid) + sizeof(IShape);
    result[2] = all[id.x].shape.area() + solids[id.x].volume();
    solids[id.y] = Cube();
    if (id.y > 0)
        all[id.y].shape = Path();
    else
        all[id.y].shape = Square(id.x);
}
