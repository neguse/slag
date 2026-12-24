// Integers that their type does not have, and those that count as another type.
int64_t take(int64_t x) { return x; }
int64_t take(uint64_t x) { return 0; }
void main()
{
    int64_t a = 9223372036854775807;
    int64_t b = -9223372036854775808;
    int64_t c = take(9223372036854775808);
    int64_t d = 18446744073709551616;
    uint e = 5000000000u;
    int64_t f = 9223372036854775808z;
}
