// Pointers between which the program chooses while it runs.
// No target gets a pointer to shared memory as a value, so the choice has to become one between indices.
groupshared int data[8];

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    for (int i = 0; i < 8; i++)
        data[i] = 10 + i;
    Ptr<int, Access.ReadWrite, AddressSpace.GroupShared> a = __getAddress(data[id.y + 2]);
    Ptr<int, Access.ReadWrite, AddressSpace.GroupShared> b = __getAddress(data[id.y + 5]);
    let p = select(id.x == 0, a, b);
    let q = id.x == 0 ? a : b;
    printf("%d %d\n", *p, *q);
}
