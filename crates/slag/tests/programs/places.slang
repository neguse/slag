// Functions that give places, which the caller reads, changes and passes on.
static int numbers[3];

struct Pair
{
    int first;
    int second;

    Ref<int> pick(int i)
    {
        return numbers[i == 0 ? 0 : 1];
    }
    [mutating] Ref<int> last()
    {
        return second;
    }
}

interface IRow
{
    Ref<int> at(int i);
}
struct Row : IRow
{
    Ref<int> at(int i)
    {
        return numbers[i];
    }
}

int change<T : IRow>(T row)
{
    row.at(2) = 40;
    row.at(2) += 2;
    return row.at(2);
}

void bump(inout int x)
{
    x++;
}

// These names are words before a type elsewhere.
int written(inout int vertices[2], inout Pair point)
{
    vertices[1] = 4;
    point.pick(1) = vertices[1] + 1;
    return vertices[0] + point.second;
}

void main()
{
    Pair p = { 1, 2 };
    bump(p.last());
    p.last() *= 5;
    p.pick(1) = 7;
    printf("%d %d %d\n", p.second, change(Row()), numbers[1]);

    int both[2] = { 1, 2 };
    printf("%d %d\n", written(both, p), both[1]);

    String s;
    printf("[%s]\n", s);
    s = "ab";
    printf("[%s]\n", s);
}
