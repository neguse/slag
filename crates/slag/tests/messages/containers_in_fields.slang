// The code names no container, and the values that it uses still have one.
import slang.collections;

RWStructuredBuffer<int> results;

struct Holder
{
    ArrayList<int> list;
    int id;
}
static Optional<Holder> holder;

struct Direct
{
    int id;
    RuntimeArrayObject<float> objects;
}
static Optional<Direct> direct;

[shader("compute")]
[numthreads(1, 1, 1)]
void readHolder()
{
    results[0] = holder.hasValue ? holder.value.id : 3;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void readDirect()
{
    results[1] = direct.hasValue ? direct.value.id : 4;
}
