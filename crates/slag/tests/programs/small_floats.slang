// Floats that are only stored and converted.

uint bits<T : ICoopElement>(T x) { return bit_cast<uint8_t>(x); }

float back<T : IFloatingPointCoopElement>(T x) { return floatCast<float>(x); }

void main()
{
    float values[] = { 1, -2, 1.25, 448, 450, 0.0146484375, 0.0009765625, 1e30, 3.3 };
    for (int i = 0; i < 9; i++)
    {
        float x = values[i];
        FloatE4M3 a = FloatE4M3(x);
        FloatE5M2 b = FloatE5M2(x);
        BFloat16 c = BFloat16(x);
        printf("%g: %x %x %x\n", x, bits(a), bits(b), uint(bit_cast<uint16_t>(c)));
        if (abs(x) < 400)
            printf("  %g %g %g\n", back(a), float(b), back(c));
    }

    // Constants give the same bits as values that are only known when the program runs.
    printf("%x %x %x\n", bits(FloatE4M3(1.25f)), bits(FloatE5M2(3)), uint(bit_cast<uint16_t>(BFloat16(1.25f))));

    vector<FloatE4M3, 4> v = bit_cast<vector<FloatE4M3, 4>>(0x48444038u);
    float4 f = float4(v);
    printf("%g %g %g %g\n", f.x, f.y, f.z, f.w);
    vector<BFloat16, 2> w = vector<BFloat16, 2>(f.yz);
    printf("%x\n", bit_cast<uint>(w));
    half h = half(v.z);
    printf("%g\n", float(h));
}
