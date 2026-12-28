interface IShape
{
    IShape next();
}

struct Nested<T> : IShape
{
    T inside;
    IShape next() { return Nested<Nested<T>>(); }
}

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    IShape shape = Nested<int>();
    shape = shape.next();
    result[0] = 1;
}
