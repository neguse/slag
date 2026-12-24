// Arithmetic on numbers of all kinds, and conversions between them.
static constexpr int four = 4;
void main()
{
    constexpr int two = 2;
    int sized[four * two] = { 1, 2 };
    printf("%d %d\n", int(countof(sized)), sized[1]);
    int a = 7, b = -3;
    printf("%d %d %d %d\n", a / b, a % b, -a / 2, a * b);
    uint u = 0xFFFFFFFFu;
    printf("%u %u %d\n", u + 2, u / 3, int(u));
    printf("%d %d %u\n", b >> 1, b << 2, u >> 28);
    printf("%d %d %d %d\n", 6 & 3, 6 | 3, 6 ^ 3, ~6);
    float f = 7.75;
    printf("%f %d %d %u\n", f / 2, int(f), int(-f), uint(f));
    bool yes = a > b, no = a == b;
    printf("%d %d %d\n", int(yes), int(no), int(yes && !no));
    half h = half(1.0 / 3.0);
    double d = 1.0L / 3.0L;
    printf("%f %.12f\n", float(h), d);
    int64_t big = 1LL << 40;
    uint16_t small = uint16_t(70000);
    int8_t tiny = int8_t(200);
    printf("%lld %d %d\n", big, int(small), int(tiny));
    int i = 5;
    int j = i++ + ++i;
    i += 3; i -= 1; i *= 2; i /= 3; i %= 4; i <<= 3; i |= 1; i ^= 3; i &= 14;
    printf("%d %d\n", i, j);
    printf("%d %d\n", 0x1F, 0b1011);
    printf("%f %f %f\n", min(1.5, 2.5), clamp(5.0, 0.0, 1.0), lerp(1.0, 3.0, 0.25));
    printf("%d %d %d\n", __floatAsInt(1.0), __floatAsInt(-0.0), int(__floatAsInt(half(-1))));
}
