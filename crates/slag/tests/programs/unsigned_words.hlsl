// `unsigned` without another word is `uint`, also where the program has its own type of that name.
RWStructuredBuffer<uint> numbers;

unsigned halve(unsigned value)
{
    return value / 2;
}

namespace Own
{
    struct uint {};
    unsigned int add(unsigned value)
    {
        unsigned int most = (unsigned)-1;
        return value + most / 2;
    }
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    vector<unsigned, 2> pair = 0xfffffffe;
    printf("%u %u %u\n", halve(pair.x), Own::add(halve(pair.y)), sizeof(unsigned int));
}
