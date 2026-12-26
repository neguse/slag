// A buffer that grows can give resources on Metal, but nothing there can write one.
AppendStructuredBuffer<StructuredBuffer<int> > grown;
ConsumeStructuredBuffer<StructuredBuffer<int> > shrunk;
RWStructuredBuffer<int> result;
StructuredBuffer<int> given;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill()
{
    result[0] = shrunk.Consume()[0];
    grown.Append(given);
}
