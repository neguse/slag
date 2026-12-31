// The bits of numbers with 64 bits, for which some targets only have instructions with 32.
[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    // Nobody knows this number before the program runs, so the compiler cannot compute the results itself.
    uint one = WaveGetLaneCount() > 0 ? 1 : 0;
    uint64_t a = (uint64_t(one) << 40) | 5;
    printf("%d %d %d\n", countbits(a), firstbithigh(a), firstbithigh(uint64_t(one) << 3));
}
