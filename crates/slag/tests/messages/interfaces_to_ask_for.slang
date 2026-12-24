interface IArea
{
    float area();
    static This make();
}
interface IStore<T>
{
    T load();
}
struct Square : IArea
{
    float side;
    float area() { return side * side; }
    static Square make() { return { 1.0 }; }
}

// The value of a generic parameter has only what its constraints promise.
float twice<T>(T shape)
{
    return shape.area() * 2.0;
}
T made<T>()
{
    return T.make();
}
int loaded<S>(S store)
{
    return store.load();
}

// These parameters are numbers and not types.
int sized<N : int>()
{
    return 1;
}
int shaped<each D : int>()
{
    return 1;
}
