// Subscripts and properties of `static` variables work on the variables themselves.
struct Row
{
    int numbers[4];
    __subscript(int i) -> int
    {
        get { return numbers[i]; }
        [mutating] set { numbers[i] = newValue; }
    }
    property int first
    {
        [nonmutating] get { return numbers[0]; }
        [mutating] set { numbers[0] = newValue; }
    }
    [mutating] void swapEnds()
    {
        int last = numbers[3];
        numbers[3] = numbers[0];
        numbers[0] = last;
    }
}
struct Rows { Row rows[2]; int count; }

static Row row = { { 1, 2, 3, 4 } };
static const Row fixed = { { 5, 6, 7, 8 } };
static Rows rows = {};

struct Kept<T>
{
    static Row row;
    static T other;
    property T value
    {
        get { return other; }
        set { other = newValue; }
    }
}

// The setter's own variable is also the one that this function reads.
int change(int i, int x)
{
    row[i] = x;
    row[i] += row.first;
    return row[i];
}

void show(Row r) { printf("%d %d %d %d\n", r[0], r[1], r[2], r[3]); }

void main()
{
    row[1] = row[2] + fixed[3];
    row.first = change(2, 10);
    show(row);
    row.swapEnds();
    show(row);
    for (int i = 0; i < 2; ++i)
    {
        rows.rows[i][i + 1] = 20 + i;
        rows.rows[i].first = fixed.first * i;
        rows.count++;
    }
    show(rows.rows[0]);
    show(rows.rows[1]);
    Kept<Row> kept;
    Kept<Row>.row = fixed;
    Kept<Row>.row[2] = rows.count;
    kept.value = Kept<Row>.row;
    Kept<Row>.other[1] = 30;
    show(Kept<Row>.row);
    show(kept.value);
}
