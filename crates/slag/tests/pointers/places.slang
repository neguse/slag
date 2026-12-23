// Pointers on targets that have some. `validate.py` does not find this file, because not every target can compile it.

struct Item
{
    int count;
    float3 place;
    int all[4];
}

uniform float3* places;
uniform float3[2]* pairs;
uniform Item* items;

RWStructuredBuffer<Item> buffer;
RWStructuredBuffer<float> result;
groupshared int shared[16];

[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    // Three numbers take up 12 bytes behind a pointer.
    result[0] = places[id.x].y + pairs[id.x][1].z;
    items[id.x].place = places[2];
    int* inner = __getAddress(items->all[1]);
    inner[id.y] = 4;

    // An element of a buffer, and a step from it.
    int* element = __getAddress(buffer[id.x].all[1]);
    element[2] = 5;

    // A pointer that moves through shared memory.
    let first = __getAddress(shared[0]);
    for (var p = first; p < first + 8; p++)
        *p = 3;
    let chosen = id.x == 0 ? first : first + 8;
    result[1] = *chosen;
}
