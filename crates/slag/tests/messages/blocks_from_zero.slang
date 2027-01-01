// No number becomes a block, but '(ParameterBlock<T>)0' is an empty one.
struct Values { uint a; float b; }
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    ParameterBlock<Values> values = (ParameterBlock<Values>)0;
    result[0] = values.a;
}
