// A header with all that a header usually has, and without a guard.
#define SCALE 2
#define BRIGHT 3
struct Light { float3 color; float size; };
enum Kind { Sun, Lamp };
interface IShape { float area(); };
extension Light : IShape { float area() { return size * SCALE; } }
static const float PI = 3.14;
var guess = 1;
typedef float3 Color;
Texture2D albedo;
cbuffer Frame { float4x4 view; };
ConstantBuffer<Light> sun;
float half_of(float x) { return x / SCALE; }
float half_of(float2 x) { return x.x / SCALE; }
float later(float x);
T id<T>(T x) { return x; }
