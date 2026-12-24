// Numbers with a point where a target needs whole ones.
static const int8_t SMALL = (int8_t)300.0f;
void convert(int x)
{
    int a = (int)2147483647.0;
    uint b = uint(-1.0);
    int c = (int)-7.9;
    switch (x) { case (int)1e20: break; }
    int d[(int)5e9 == 0 ? 1 : 2];
}
void operate(float x, half h, float3 v, int i)
{
    let a = x | i;
    let b = i << x;
    let c = ~h;
    let d = v ^ v;
}
