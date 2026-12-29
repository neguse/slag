// targets: metal-3.1 hlsl-6.6
// Indexes that are wrong, but nothing of them is left in the output.
static const int LIGHTS = 0;
RWStructuredBuffer<int> result;

// Nothing calls it.
int past_the_end(int3 v) { return v[3]; }

int fifth(int list[4]) { return list[4]; }

// Where a wrong index leads changes nothing about what has a value.
int between()
{
    int list[3];
    int first = list[0];
    return first + list[3];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    int list[4] = { 1, 2, 3, id.x };
    int unused = list[-1];
    fifth(list);
    int written[1];
    written[2] = 5;

    // This is right for every number of lights.
    int lights[LIGHTS] = {};
    result[0] = LIGHTS > 0 ? lights[LIGHTS - 1] : 0;
    for (int i = 0; i < LIGHTS; i++)
        result[1] += lights[i] - lights[LIGHTS - 1];
    if (LIGHTS != 0)
        lights[0] = 4;
}
