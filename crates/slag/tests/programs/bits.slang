// The bits of values, also of structs, taken for something else.
struct Mixed { uint16_t a; uint16_t b; float c; bool d; }
struct Words { uint x; uint y; uint z; }
struct Late<T, let there : bool> { Conditional<T, there> value; int after; }
void main()
{
    printf("%x %g\n", asuint(1.0f), asfloat(0x40000000u));
    printf("%x\n", bit_cast<uint>(-2.0f));
    Mixed m = { uint16_t(0x1234), uint16_t(0xABCD), 1.0, true };
    Words w = bit_cast<Words>(m);
    printf("%x %x %x\n", w.x, w.y, w.z);
    Mixed back = bit_cast<Mixed>(w);
    printf("%x %x %g %d\n", uint(back.a), uint(back.b), back.c, int(back.d));
    int e; float x = frexp(12.0, e);
    printf("%g %d %d %d\n", x, e, countbits(255u), firstbithigh(256u));
    Late<float, true> t; t.value.set(2.5); t.after = 1;
    Late<float, false> f; f.value.set(2.5); f.after = 2;
    printf("%d %d %d\n", int(t.value.get().hasValue), int(f.value.get().hasValue), t.after + f.after);
    bool yes = countbits(3u) == 2;
    printf("%d %d %d\n", int(~yes), int(~true), int(~false));
    printf("%d %d %d\n", int(0x8000000000000000ull > 1ull), int(-1 < 1), int(0xFFFFFFFFu >= 1u));
}
