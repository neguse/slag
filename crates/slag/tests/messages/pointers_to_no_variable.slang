// targets: spirv glsl hlsl dxil wgsl
// Only Metal has a number for a pointer to a variable that nothing has set. Everywhere else it is the place that it leads to.
struct Bag { uint n; uint list[4]; }
typealias Shared<T> = Ptr<T, Access.ReadWrite, AddressSpace.GroupShared>;
struct Holder { Shared<uint> at; uint n; }

groupshared Bag bag;
RWStructuredBuffer<uint> result;

[noinline]
uint fill(Shared<Bag> to, uint i)
{
    to->list[i] = 7;
    return to->n;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void read()
{
    Shared<uint> at;
    result[0] = *at;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void add()
{
    Shared<uint> at;
    InterlockedAdd(*at, 3);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void hand_on(uint i : SV_GroupIndex)
{
    Shared<Bag> at;
    result[0] = fill(at, i);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void of_a_struct()
{
    Holder h;
    h.n = 3;
    result[0] = *h.at + h.n;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void null()
{
    Shared<uint> at = nullptr;
    result[0] = *at;
}
