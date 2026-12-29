// Values of interfaces need a value like all others. Which type they have is part of it.
interface IShape { int area(); }
struct Square : IShape { int side; int area() { return side * side; } }
struct Drawing
{
    IShape shape;
    int color;
    __init() { color = 1; }
}
StructuredBuffer<IShape> shapes;
RWStructuredBuffer<int> output;

static IShape first;
groupshared IShape shared;
static IShape chosen;
void choose() { chosen = shapes[0]; }

int is_square(IShape s) { return s is Square ? 1 : 0; }

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    IShape a;
    output[0] = a is Square ? 1 : 0;
    IShape b;
    output[1] = is_square(b);
    IShape c;
    if (id.x > 0) c = shapes[1];
    output[2] = c.area();
    output[3] = is_square(first) + is_square(shared);
    // Some function sets this one, so nothing is said about it.
    choose();
    output[4] = is_square(chosen);
    Drawing d = Drawing();
    output[5] = d.color;
}
