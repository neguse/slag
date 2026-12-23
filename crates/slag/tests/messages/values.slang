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
    float m = p;
    let unknown;
    int zero = 1 / 0;
    const int fixed = 1;
    fixed = 2;
    5 = i;
}
