// targets: spirv glsl
#version 450
layout(std430, binding = 0) writeonly buffer Result { int count; vec4 data[]; } result;
layout(std430, binding = 1) buffer Mixed { writeonly int told; int both; } mixed;
layout(std430, binding = 2) writeonly buffer Total { uint total; };
layout(std430, binding = 3) writeonly buffer Fine { vec4 fine[]; };
int twice(int x) { return 2 * x; }
[shader("compute")]
[numthreads(1, 1, 1)]
void read()
{
    mixed.both = twice(mixed.told);
    if (result.count > 3)
        mixed.both += 1;
    result.data[1] = vec4(1.0) + result.data[0];
    atomicAdd(total, 1u);
    fine[0].x = 1.0;
}
