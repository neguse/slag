// `void` has the same component that every scalar has, so a call that returns nothing can have one behind it.
static int calls = 0;
void count() { calls++; }
void set(out int value) { value = 7; }

void main()
{
    int value;
    count().x;
    (count()).r;
    count().xx;
    count().x.r;
    set(value).x;
    printf("%d %d\n", calls, value);
}
