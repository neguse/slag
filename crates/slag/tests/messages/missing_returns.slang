// Functions that can end without a value. Only targets that can say so take them.
RWStructuredBuffer<int> output;
int in_one_branch(int x)
{
    if (x > 0)
        return 1;
}
int endless(int x)
{
    while (true)
    {
        x++;
    }
}
int not_called(int x) { }

[numthreads(1, 1, 1)]
[shader("compute")]
void entry() { output[0] = in_one_branch(1) + endless(2); }
