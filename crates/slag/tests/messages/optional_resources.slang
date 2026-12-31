// A resource cannot be absent. The declaration says it once, and the values of the declared thing do not say it again.
RWStructuredBuffer<int> results;

static Optional<StructuredBuffer<int>> global = none;

struct Material
{
    Optional<Texture2D> map = none;
}

int with_default(Optional<SamplerState> sampler = none)
{
    return sampler.hasValue ? 1 : 0;
}

Optional<Texture2D> find()
{
    return none;
}

bool is_there<T>(Optional<T> value)
{
    return value.hasValue;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Optional<Texture2D> local = none;
    Optional<Texture2D> several[2] = { none, none };
    Optional<LineStream<float4>> lines = none;
    let found = find();
    Material material;
    if (local.hasValue)
        results[1] = 1;
    // Only the call says for which type it wants one that is absent.
    results[2] = is_there<Texture2D>(none) ? 1 : 0;
    results[0] = with_default() + (found.hasValue ? 1 : 0) + (global.hasValue ? 1 : 0);
}
