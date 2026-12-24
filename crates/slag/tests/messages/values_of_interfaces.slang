interface IShape
{
    associatedtype Unit;
    Unit unit();
    float measure(Unit unit);
}

float compare(IShape a, IShape b)
{
    return a.measure(b.unit());
}
