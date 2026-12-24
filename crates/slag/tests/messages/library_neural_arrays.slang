// What a program asks of the module is wrong at the place where it asks.
import slang.neural;

RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(1, 1, 1)]
void arrays()
{
    float few[3] = { 1, 2, 3 };
    float many[5] = { 1, 2, 3, 4, 5 };
    numbers[0] = InlineVector<float, 4>(many)[0];
    numbers[1] = InlineVector<float, 4>(few)[0];
}
