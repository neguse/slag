// targets: hlsl
RWStructuredBuffer<uint> output;

[shader("compute")] [numthreads(1, 1, 1)]
void hashes(uint3 id : SV_DispatchThreadID)
{
    String text = id.x > 0 ? "one" : "two";
    output[0] = getStringHash(text);
}
