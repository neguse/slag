// A type parameter without a constraint has to be known, but the type of an interface value can depend on the value.
interface IShape { float area(); }
struct Disc : IShape { float r; float area() { return r * r; } }
struct Square : IShape { float a; float area() { return a * a; } }

T identity<T>(T value) { return value; }

IShape make(uint n)
{
    if (n == 0)
        return Disc(1);
    return Square(2);
}

RWStructuredBuffer<float> result;

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    IShape shape = make(id.x);
    result[0] = identity(shape).area();
    IShape again = identity(shape);
    result[1] = again.area();
    result[2] = identity<IShape>(shape).area();
}
