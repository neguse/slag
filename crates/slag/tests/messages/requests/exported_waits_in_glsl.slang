// Only `main` can make the threads of a pixel wait for each other in GLSL.

RWTexture2D<float4> image;
export void waits(uint2 at)
{
    beginInvocationInterlock();
    image[at] += 1;
    endInvocationInterlock();
}
