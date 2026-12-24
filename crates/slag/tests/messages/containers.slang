// Containers need memory that only programs for a host have.
import slang.collections;

RWStructuredBuffer<int> results;
static Dictionary<int, int> table;

[shader("compute")]
[numthreads(1, 1, 1)]
void look()
{
    results[0] = table[1].value;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void grow()
{
    ArrayList<int> list;
    list.append(1);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compare(ConstantBuffer<int> seed)
{
    String key = "key";
    results[0] = int(key.getHashCode());
}

[shader("compute")]
[numthreads(1, 1, 1)]
void allocate()
{
    var few = new RuntimeArrayObject<int>(4);
    results[0] = few[0] + int(__isUniquelyReferenced(few));
}
