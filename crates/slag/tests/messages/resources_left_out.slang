// targets: hlsl metal wgsl spirv
// Resources that a list or an assignment leaves out are gone on every target, and each of them is named once.

Texture2D<float4> grass;
RWStructuredBuffer<float4> colors;

struct Ground
{
    Texture2D<float4> image;
    float scale;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void of_an_empty_array()
{
    Texture2D<float4> pages[2] = {};
    colors[0] = pages[1].Load(int3(0));
}

[shader("compute")]
[numthreads(1, 1, 1)]
void of_a_short_list()
{
    Texture2D<float4> pages[2] = { grass };
    colors[1] = pages[0].Load(int3(0)) + pages[1].Load(int3(0));
}

[shader("compute")]
[numthreads(1, 1, 1)]
void of_an_array_of_structs()
{
    Ground all[2] = {};
    colors[2] = all[1].image.Load(int3(0)) * all[1].scale;
}

// Nothing has set the image, although something has set the struct.
[shader("compute")]
[numthreads(1, 1, 1)]
void of_a_struct()
{
    Ground here;
    here.scale = 2;
    colors[3] = here.image.Load(int3(0)) * here.scale;
}

float4 read(Texture2D<float4> image) { return image.Load(int3(0)); }

[shader("compute")]
[numthreads(1, 1, 1)]
void of_a_variable()
{
    Texture2D<float4> image;
    colors[4] = image.Load(int3(0));
}
