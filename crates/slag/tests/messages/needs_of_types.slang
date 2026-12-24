// What a type needs, its members need as well, also those of a type with parameters.
[require(cuda)]
struct Few<T>
{
    int count;
    __init() { count = 0; }
    [mutating] void add(T value) { count++; }
    static int most() { return 4; }
    property int left { get { return 4 - count; } }
}

[require(cuda)]
struct Plain
{
    int count;
    __init() { count = 0; }
    int doubled() { return count * 2; }
}

class Thing
{
    int value;
    __init(int start) { value = start; }
}

RWStructuredBuffer<int> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void make()
{
    Few<int> few;
    results[0] = few.count;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void call(StructuredBuffer<Few<int>> all)
{
    results[0] = all[0].left;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void callStatic()
{
    results[0] = Few<int>.most();
}

[shader("compute")]
[numthreads(1, 1, 1)]
void makePlain()
{
    Plain plain;
    results[0] = plain.doubled();
}

[shader("compute")]
[numthreads(1, 1, 1)]
void makeObject()
{
    results[0] = (new Thing(3)).value;
}
