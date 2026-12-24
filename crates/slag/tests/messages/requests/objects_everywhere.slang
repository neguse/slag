class Counter { int value; }
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void fill()
{
    Counter counter = new Counter();
    counter.value = 1;
    output[0] = counter.value;
}
