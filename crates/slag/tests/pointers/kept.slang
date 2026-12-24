// targets: spirv metal
// Structs, arrays and functions pass pointers to `groupshared` memory on. A target has only the way to each place.
groupshared int slots[8];
RWStructuredBuffer<int> result;

typealias Slot = Ptr<int, Access::ReadWrite, AddressSpace::GroupShared>;

struct Cursor
{
    Slot at;
    int passed;

    [mutating] void move(int to)
    {
        at = __getAddress(slots[to]);
        passed++;
    }
    int read() { return *at + passed; }
}

struct Pair
{
    Cursor cursor;
    int sum;
}

Cursor start(int i)
{
    Cursor c;
    c.at = __getAddress(slots[i]);
    c.passed = 0;
    return c;
}

int unread(Cursor c) { return c.passed * 100; }

Slot either(int i)
{
    if (i > 3)
        return __getAddress(slots[i]);
    return __getAddress(slots[0]);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_GroupID)
{
    int n = int(id.x);
    for (int i = 0; i < 8; i++)
        slots[i] = i * 10;

    // The struct changes in one branch and in each round.
    Pair p = { start(n + 1), 0 };
    if (n == 0)
        p.cursor.move(3);
    for (int i = 4; i < 7; i++)
    {
        p.cursor.move(i);
        p.sum += p.cursor.read();
    }
    result[0] = p.sum;
    result[1] = p.cursor.read() + unread(p.cursor);

    // One of two places.
    Slot chosen = n > 1 ? __getAddress(slots[1]) : __getAddress(slots[2]);
    *chosen += 1;
    result[2] = slots[2];
    *either(n + 5) = 7;
    result[3] = slots[5];
    Slot both[2] = { chosen, either(n) };
    result[4] = *both[0] + *both[1];
}
