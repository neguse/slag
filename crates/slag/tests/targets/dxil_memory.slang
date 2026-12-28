// targets: dxil
// What DXIL keeps in memory is only what an index chooses while the shader runs.
RWStructuredBuffer<float> numbers;
static uint count = 0;
static const float ONLY[1] = { 5.0 };

void add(float x)
{
    numbers[count++] = x;
}

struct List
{
    float data[8];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    // The variable is a number that changes on the way, so both places are known.
    add(1.0);
    add(2.0);
    // The only element is a value, whatever the index is.
    float single[1];
    single[id.x] = numbers[id.y];
    add(single[id.y]);
    add(ONLY[id.x]);
    float1x1 cell = float1x1(numbers[id.z]);
    cell[id.x][id.y] += 1.0;
    add(cell[id.y][id.x]);
    // Four elements are open, and the table has zeros for them.
    List list;
    [ForceUnroll]
    for (int i = 0; i < 4; i++)
        list.data[i] = i + 1;
    add(list.data[id.x]);
    // Two conditions are compared as bits.
    bool isFirst = numbers[id.x] > 0.0, isLast = numbers[id.y] > 0.0;
    add(isFirst == isLast ? 6.0 : 7.0);
}
