// The left side of a comma runs once, also when it is an assignment.

static int calls = 0;

int called(int x)
{
    calls += 1;
    return x;
}

void main()
{
    int a = 1, b = 2;
    a = a + 5, b = b + 3;
    printf("%d %d\n", a, b);

    int c = (a = a * 2, called(a));
    printf("%d %d %d\n", a, c, calls);

    a = called(a) + 1, called(b);
    printf("%d %d\n", a, calls);

    int sum = 0;
    for (int i = 0, j = 0; i < 4; i = i + 1, j = j + 2)
        sum = sum + j, b = b ^ sum;
    printf("%d %d\n", sum, b);
}
