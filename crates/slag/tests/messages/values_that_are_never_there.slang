// targets: hlsl
RWStructuredBuffer<int> output;

Optional<int> nothing() { return none; }

[shader("compute")] [numthreads(1, 1, 1)]
void reads()
{
    Optional<int> empty = none;
    output[0] = empty.value;
}

[shader("compute")] [numthreads(1, 1, 1)]
void never_set()
{
    Optional<int> unset;
    output[0] = unset.value;
}

uniform Conditional<Texture2D<int>, false> image;

[shader("compute")]
[numthreads(1, 1, 1)]
void of_a_resource()
{
    output[0] = image.get().value.Load(int3(0));
}
