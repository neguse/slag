// targets: hlsl metal
// DXC and Apple's compiler replace a loop that only adds up integers by a product, and then break off or refuse what they have made.
// Such a loop gets a way out that is never taken, but that they do not see through.

StructuredBuffer<uint> given;
RWStructuredBuffer<uint> found;
RWStructuredBuffer<uint64_t> wide;

uint triangle(uint count)
{
    uint sum = 0;
    for (uint i = 0; i < count; i++)
        sum += i;
    return sum;
}

int downwards(int count)
{
    int sum = 0;
    for (int i = count; i != 0; i--)
        sum -= i * 3;
    return sum;
}

uint at_least_once(uint count)
{
    uint sum = 0;
    uint i = 1;
    do
    {
        sum += i << 2;
        i++;
    } while (i < count);
    return sum;
}

uint sums_of_sums(uint count)
{
    uint sum = 0, sums = 0;
    for (uint i = 0; i < count; i++)
    {
        sum += i;
        sums += sum;
    }
    return sums;
}

uint2 both(uint2 count)
{
    uint2 sum = 0;
    for (uint i = 0; i < count.y; i++)
        sum += uint2(i, i * 2);
    return sum;
}

uint small(uint16_t count)
{
    uint16_t sum = 0;
    for (uint16_t i = 0; i < count; i++)
        sum += i;
    return sum;
}

uint64_t large(uint64_t count)
{
    uint64_t sum = 0;
    for (uint64_t i = 0; i < count; i++)
        sum += i;
    return sum;
}

// These stay as they are, because the compilers know the number of rounds or have something else to do.
uint others(uint count)
{
    uint sum = 0;
    for (uint i = 0; i < 100; i++)
        sum += i;
    uint more = 0;
    for (uint i = 0; i < count; i++)
        more = max(more, given[i]);
    return sum + more;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint count = given[id.x];
    found[0] = triangle(count);
    found[1] = downwards(count);
    found[2] = at_least_once(count);
    found[3] = sums_of_sums(count);
    found[4] = dot(both(id.xy), 1);
    found[5] = small((uint16_t)count);
    wide[0] = large(count);
    found[6] = others(count);
}

struct Pixel { float4 place : SV_Position; nointerpolation uint count : COUNT; };

// A shader for pixels takes nothing more than before, because the stage before it would have to give it.
[shader("fragment")]
float4 paint(Pixel pixel) : SV_Target
{
    return triangle(pixel.count);
}
