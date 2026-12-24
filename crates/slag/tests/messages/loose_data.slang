// What looks like a variable outside of functions is a parameter that the host sets.

float scale;
const int count;
struct Light { float3 color; Texture2D shadow; }
Light lights[2];
[[vk::binding(1)]] float bound;

uniform float meant;
static float variable;
Texture2D image;
RWStructuredBuffer<float> output;

[shader("compute")]
[numthreads(1, 1, 1)]
void start() {
    output[0] = scale + count + lights[0].color.x + bound + meant + variable;
}
