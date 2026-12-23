// Values of a struct are made without 'new', so none of them can stand for a class.

interface IGet { int get(); }

class Counter : IGet
{
    int value = 3;
    int get() { return value; }
}

struct Same<T : IGet> : IGet = T;

struct Shelf { Same<Counter>[2] counters; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Same<Counter> one;
    Shelf shelf;
    printf("%d %d\n", one.get(), shelf.counters[1].get());
}
