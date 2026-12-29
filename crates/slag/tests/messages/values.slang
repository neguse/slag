struct Point { float x; float y; }
int whole(float x) { return x; }
void main()
{
    float3 position = float2(1, 2);
    float4 color = float4(position, 1, 2);
    Point p = 3;
    Point q = { 1, 2, 3 };
    float2 cut = float3(1, 2, 3);
    int i = 2.5;
    uint big = 5000000000;
    bool b = "text";
    int list[3] = { 1, 2, 3, 4 };
    int past = list[3];
    int one[1] = { 1 };
    int behind = one[1];
    float m = p;
    let unknown;
    int zero = 1 / 0;
    const int fixed = 1;
    fixed = 2;
    5 = i;
}
float3 direction(float4 v, float3 w[2], float s)
{
    float3 a = v * s;
    float4 b = w[1];
    float c = w[0];
    b = s + c > 0 ? w[0].xy : w[1].xy;
    return (v);
}
struct Sized { int n; __init(int x) { n = x; } }
T empty<T : IFloat>() { return T(); }
void build()
{
    float2 v2 = 0;
    float3 a = float3(1, 2);
    float4 b = float4(v2, v2, 1);
    float2 c = float2(v2, 1);
    float3 d = float3("a", 1, 2);
    float e = float();
    float3x3 f = float3x3();
    Sized g = Sized();
}
