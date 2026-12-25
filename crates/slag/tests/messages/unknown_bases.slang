// What a type gets from a base or a constraint that nobody can find is not wrong as well.
struct Child : Missing
{
    float own;
    float f() { return size + own; }
    float g() { return this.width; }
    struct Inner
    {
        float h() { return depth; }
    }
}

extension AlsoMissing
{
    float f() { return size; }
    float g() { return this.width; }
}

interface IDerived : IMissing
{
    float k();
}

struct Itself : Itself.Part
{
}

float of_child(Child one)
{
    return one.f() + one.length + one.length();
}

float of_derived<T : IDerived>(T x)
{
    return x.nothing() + x.k();
}

float of_missing<T>(T x) where T : IMissing
{
    return x.nothing();
}

// Of these, everything is known.
struct Whole
{
    float own;
    float f() { return size; }
}

float of_whole<T : IWhole>(Whole one, T x)
{
    return one.length + x.nothing();
}

interface IWhole
{
}

RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    result[0] = 1;
}
