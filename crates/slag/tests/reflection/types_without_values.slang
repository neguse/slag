// What stands for no value takes no room, and what comes behind it lies where it would be without it.
struct Box<T> { T held; int more; }
cbuffer Params
{
    void* first;
    uint choice;
    Box<void> none;
    void* list[3];
    Box<void> many[2];
    Box<void>* far;
    uint last;
}
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute() { result[0] = *(float*)first + last; }
