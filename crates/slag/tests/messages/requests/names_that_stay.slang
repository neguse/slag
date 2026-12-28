// The host looks for the parameters by their names in the source.

cbuffer Settings { float technique; float scale; }
cbuffer More { float scale2; float compile; }
RWStructuredBuffer<float> pass;
RWStructuredBuffer<float> list;

namespace other { RWStructuredBuffer<float> list; }

[shader("compute")]
[numthreads(1, 1, 1)]
void fill()
{
    pass[0] = technique * scale;
    list[0] = scale2 + compile;
    other.list[0] = 1;
}
