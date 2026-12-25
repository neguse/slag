// Names of members that stand alone, and what a wrong name most likely means where it stands.
struct Input { float2 uv; float3 normal; }
struct Output { float4 color; float2 uv; }
struct Frame { float time; }
struct Material
{
    float rough;
    Frame frame;
    float shade() { return rougth * time; }
}
ConstantBuffer<Frame> frame;
cbuffer Light { float power; } light;
Texture2D diffuse;
SamplerState smp;
Material material;

float one(Input input) { return normal.x + uv.y; }
float4 two(Input input) { Output output = {}; output.uv = uv; return output.color; }
float three() { return time + power + rough; }
float four() { return shade(); }
float4 five() { return Sample(smp, float2(0)); }

// A function is no value here, a variable cannot be called, and neither of them is a type.
float powers(float x) { return x; }
float six(float light1) { return powr1 + light2(1) + powerz; }
float seven(float colour) { return (color)1 + Colour(2); }

// The nearest variable with a name hides the others.
float eight(Frame material) { return rough; }

struct Point { float2 at; float2 size; }
float nine(Point p) { return p.siez.x; }
void main() { }
