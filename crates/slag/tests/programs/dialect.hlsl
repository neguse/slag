// What is different in sources of HLSL.
int left(inout int calls) { calls++; return 3 - calls; }
int counted() { static int calls = 10; calls++; return calls; }
void main()
{
    // The variable of a loop stays until the end of the block, and hides one from before the loop.
    int i = 100, sum = 0;
    for (int i = 0; i < 3; ++i) sum += i;
    printf("%d %d\n", i, sum);
    for (int i = 5; i < 7; ++i) sum += i;
    { for (int i = 0; i < 2; ++i) sum += 100; }
    printf("%d %d\n", i, sum);
    // A condition can declare a variable, which the `else` sees as well.
    int calls = 0;
    if (int n = left(calls)) printf("yes %d\n", n); else printf("no %d\n", n);
    if (int n = 0) printf("yes %d\n", n); else if (int m = n + 4) printf("no %d %d\n", n, m);
    while (int n = left(calls)) { if (n == 1) continue; printf("%d\n", n); break; }
    printf("%d\n", calls);
    if (const float half_of = 0.5) printf("%g\n", half_of);
    if (static int kept = 0) printf("kept\n"); else { kept++; printf("%d\n", kept); }
    printf("%d %d\n", counted(), counted());
    // The last variable of a loop counts, even when one with its name stands before it in the same statement.
    for (int k = 0, k = 2; k < 4; ++k) sum += k;
    printf("%d %d\n", k, sum);
}
