// An atomic variable stays where it is, and numbers go in and come out.
struct Counter
{
    Atomic<uint> count;
    property uint value { [constref] get { return count.load(); } }
}
groupshared Atomic<int> total;
groupshared Counter counters[2];

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    total = 3;
    int old = total.add(4);
    printf("%d %d\n", old, total.load());
    total += 2;
    int before = total++;
    printf("%d %d\n", before, total.exchange(-1));
    counters[1].count = 7;
    counters[1].count |= 8;
    printf("%u %d\n", counters[1].value, total.load());
}
