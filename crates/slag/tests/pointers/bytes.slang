// targets: metal
// Metal has addresses of `groupshared` memory, so a pointer can lead to something of another type there.
struct Two { uint a; uint16_t b; uint16_t c; };
groupshared Two pairs[3];
groupshared uint words[4];
RWStructuredBuffer<uint> result;

typealias Shared<T> = Ptr<T, Access::ReadWrite, AddressSpace::GroupShared>;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_GroupID)
{
    int i = int(id.x) + 1;
    for (int k = 0; k < 3; k++)
    {
        pairs[k].a = 0x04030201 * (k + 1);
        pairs[k].b = uint16_t(0x0605 + k);
        pairs[k].c = uint16_t(0x0807 - k);
    }
    // What is stored through one type is seen through the other, and nothing may be read or stored earlier or later.
    let p = (Shared<uint8_t>)__getAddress(pairs);
    result[0] = p[0];
    pairs[0].a = 7;
    result[1] = *p;
    *p = uint8_t(9);
    result[2] = pairs[0].a;
    p[8 * i + 5] = uint8_t(0xAB);
    result[3] = pairs[i].b;
    let q = (Shared<Two>)(p + 8 * i);
    q.a = 100;
    result[4] = pairs[i].a;
    pairs[i].c = uint16_t(5);
    result[5] = q.c;
    let w = (Shared<uint16_t>)__getAddress(words[0]);
    for (int k = 0; k < 8; k++)
        w[k] = uint16_t(k + 1);
    result[6] = words[i];
}
