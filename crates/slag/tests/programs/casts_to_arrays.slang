// A cast to an array reads its value as a list with one element, and a zero as an empty list.
struct Pair
{
    int first = 4;
    int second = 5;
}
struct Row
{
    float before;
    int numbers[3];
}

void show(int a[3]) { printf("%d %d %d\n", a[0], a[1], a[2]); }

void main()
{
    int n = 7;
    show((int[3])0);
    show((int[3])n);
    show(int[3](n));

    Pair pairs[2] = (Pair[2])0;
    printf("%d %d %d %d\n", pairs[0].first, pairs[0].second, pairs[1].first, pairs[1].second);

    float2x2 matrices[2] = (float2x2[2])0;
    printf("%f %f\n", matrices[0][0][0], matrices[1][1][1]);
    int deep[2][2] = (int[2][2])0;
    printf("%d %d\n", deep[0][0], deep[1][1]);
    Row row = { 1.5, (int[3])0 };
    row.numbers[1] = 2;
    show(row.numbers);
    show((int[3])row.numbers);
}
