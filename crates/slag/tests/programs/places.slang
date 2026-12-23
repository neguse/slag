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

void main()
{
    Pair p = { 1, 2 };
    bump(p.last());
    p.last() *= 5;
    p.pick(1) = 7;
    printf("%d %d %d\n", p.second, change(Row()), numbers[1]);

    String s;
    printf("[%s]\n", s);
    s = "ab";
    printf("[%s]\n", s);
}
