enum Level : uint8_t { Low = 1, High = 300 }
double slow(double x) { return x; }
static const uint8_t limit = 256;
void main()
{
    float f = 1.5;
    int i = 5000000000;
    int8_t small = -200;
    slow(f);
    half h = f;
    int j = 99999999999999999999;
    int k = 089;
    float4 v = float4(float2(1, 2), 3);
    bool3 b = v;
    int m = f % 2;
    int s = f << 1;
}
