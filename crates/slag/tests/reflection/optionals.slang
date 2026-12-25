// Values that may be missing, and tuples. A pointer needs nothing beside it to say that it is missing.
enum Color { Red, Green }

struct Paint
{
    Texture2D<float4>.Handle picture;
    float2 uv;
}

struct Held
{
    float first;
    Optional<Paint*> paint;
    float between;
    Optional<Color> color;
    Optional<float3> tint;
    Tuple<Color, float1, float2> parts;
    float last;
}

struct Numbers
{
    float first;
    Optional<float2*> place;
    float last;
}

uniform Optional<Numbers*> loose;
uniform Optional<int*> beside;
ConstantBuffer<Numbers> numbers;
StructuredBuffer<Held> held;
StructuredBuffer<Optional<Texture2D<float4>.Handle>> pictures;
StructuredBuffer<Optional<Optional<int*>>> twice;
RWStructuredBuffer<float4> output;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    output[0] = numbers.first;
}
