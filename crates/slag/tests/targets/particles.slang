// A step of a simulation: buffers of structs, raw bytes, atomics, shared memory, and generic code.

interface IForce
{
    float3 at(float3 position);
}

struct Gravity : IForce
{
    float3 at(float3 position) { return float3(0, -9.8, 0); }
}

struct Spring : IForce
{
    float3 center;
    float stiffness;
    float3 at(float3 position) { return (center - position) * stiffness; }
}

struct Particle
{
    float3 position;
    float age;
    float3 velocity;
    uint flags;
}

struct Settings
{
    Spring spring;
    float step;
    uint count;
}

ConstantBuffer<Settings> settings;
StructuredBuffer<Particle> before;
RWStructuredBuffer<Particle> after;
RWStructuredBuffer<Atomic<uint>> total;
RWByteAddressBuffer log;

groupshared Atomic<uint> alive;

float3 pull<F : IForce>(F force, float3 position)
{
    return force.at(position);
}

[shader("compute")]
[numthreads(16, 1, 1)]
void step_main(uint3 id : SV_DispatchThreadID, uint index : SV_GroupIndex)
{
    if (index == 0)
        alive.store(0);
    GroupMemoryBarrierWithGroupSync();
    if (id.x < settings.count)
    {
        Particle p = before[id.x];
        p.velocity += (pull(Gravity(), p.position) + pull(settings.spring, p.position)) * settings.step;
        p.position += p.velocity * settings.step;
        p.age += settings.step;
        switch (p.flags & 3)
        {
        case 0:
            p.velocity *= 0.5;
            break;
        case 1:
        case 2:
            p.flags |= 4;
            break;
        default:
            p.age = 0;
            break;
        }
        after[id.x] = p;
        alive.add(1);
    }
    GroupMemoryBarrierWithGroupSync();
    if (index == 0)
    {
        uint count = alive.load();
        uint earlier = total[0].add(count);
        log.Store3(16, uint3(earlier, count, asuint(settings.step)));
    }
}
