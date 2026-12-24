// What has to be known when the program is compiled cannot be a value that each target decides.
RWStructuredBuffer<int> numbers;
struct Bits<let N : int> { int all[1 << N]; }
int counted<let N : int>() { int all[(1 << N) == 0 ? 1 : 2]; return all.getCount(); }

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    int direct[(1 << 40) == 0 ? 1 : 2];
    Bits<33> bits;
    Bits<3> fine;
    numbers[0] = direct.getCount() + bits.all.getCount() + fine.all.getCount();
    numbers[1] = counted<34>();
}
