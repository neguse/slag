// `This` is the type around it only where the program does not use the word for something else.
struct Counter
{
    int n;
    This twice() { return { n * 2 }; }
    int with(Counter This) { return This.n * 10 + n; }
    int local()
    {
        int This = n + 1;
        return This;
    }
}
static int This = 5;
int next(int This) { return This + 1; }

void main()
{
    Counter c = { 3 };
    printf("%d %d %d\n", c.twice().n, c.with(c.twice()), c.local());
    printf("%d %d\n", next(7), This);
    This += next(This);
    printf("%d\n", This);
}
