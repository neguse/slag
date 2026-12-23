enum Color : uint8_t { Red, Green }
struct Inner { half3 h; bool b; }
struct Empty {}
struct Data {
    float3 a; float b;
    bool3 flags;
    Inner inner[2];
    float2x3 m;
    row_major half3x2 r;
    double d;
    Color color;
    float1 one;
    int64_t big;
    Empty empty;
    uint8_t tail[3];
}
ConstantBuffer<Data> constants;
RWStructuredBuffer<Inner> storage;
uniform float first;
uniform Inner second;
[shader("compute")] [numthreads(4, 2, 1)] void main() {}
