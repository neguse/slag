// Loops, switches, labels and deferred statements.
int count(int n)
{
    defer printf("leave %d\n", n);
    if (n > 2)
        return n * 10;
    defer { printf("small %d\n", n); }
    return n;
}
bool noisy(bool b) { printf("asked "); return b; }
// The jump keeps the declarations behind it from running, but the next `case` still knows their names.
int declared_behind_a_jump(int v)
{
    int r = 0;
    switch (v)
    {
    case 1:
        return 5;
        int one = 10, two = 20;
        break;
    case 2:
        one = 3;
        two = 4;
        r = one * 10 + two;
        break;
    }
    return r;
}

void main()
{
    int sum = 0;
    for (int i = 0; i < 10; i++)
    {
        if (i == 3) continue;
        if (i == 7) break;
        sum += i;
    }
    printf("%d\n", sum);
    int n = 0;
    do { n++; } while (n < 5);
    while (true) { if (--n == 1) break; }
    printf("%d\n", n);
    for (int k = 0; k < 4; k++)
    {
        switch (k)
        {
        case 0:
        case 1: printf("low "); break;
        case 2: printf("two "); // falls through
        default: printf("rest "); break;
        }
    }
    printf("\n");
outer:
    for (int i = 0; i < 3; i++)
        for (int j = 0; j < 3; j++)
        {
            if (j == 2) continue;
            if (i == 1) break outer;
            printf("(%d %d)", i, j);
        }
    printf("\n");
    printf("%d %d\n", count(1), count(3));
    printf("%d %d %d\n", declared_behind_a_jump(1), declared_behind_a_jump(2), declared_behind_a_jump(3));
    printf("%d\n", int(noisy(false) && noisy(true)));
    printf("%d\n", int(noisy(true) || noisy(true)));
    int picked = n > 0 ? 1 : 2;
    printf("%d\n", picked);
    int order = 0;
    defer printf("%d end\n", order++);
    { defer printf("%d zero\n", order++); }
    if (order == 1) defer printf("%d one\n", order++);
    for (int i = 0; i < 2; i++) defer printf("%d loop\n", order++);
    { defer { defer printf("%d inner\n", order++); printf("%d outer\n", order++); } printf("%d first\n", order++); }
}
