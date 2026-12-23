#version 450
layout(binding = 0, offset = 0) uniform atomic_uint many[4];
uniform atomic_uint lone;
layout(offset = 8) uniform atomic_uint loose;
layout(binding = 1, offset = 6) uniform atomic_uint odd;
layout(binding = 2) uniform atomic_uint good;
void main()
{
    atomicCounterIncrement(many[0]);
    atomicCounterIncrement(lone);
    atomicCounterIncrement(good);
}
