// targets: spirv
// Nothing has set these places, but a value that a branch chooses still needs a type.

struct Holder { OutputVertices<float4, 3> corners; float size; }

RWStructuredBuffer<float> result;

OutputVertices<float4, 3> chosen(float size)
{
    OutputVertices<float4, 3> corners;
    if (size > 1)
        return corners;
    result[1] = size;
    return corners;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    chosen(id.x);
}
