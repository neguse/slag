// targets: spirv
// Reading the bits of something as another type.

struct Material { Texture2D color; int kind; }

Material material;
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void reads_a_material() { output[0] = reinterpret<int>(material); }

[shader("compute")] [numthreads(1, 1, 1)]
void reads_a_text()
{
    String text = "hello";
    output[0] = reinterpret<int>(text);
}
