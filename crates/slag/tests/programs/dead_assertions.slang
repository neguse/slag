// Which branches there are can depend on constants that only the simplified program shows.

int shift(bool wide, uint n)
{
    if (!wide)
    {
        if (n > 32)
            return -1;
        return 1;
    }
    return 2;
}

int pick<let N : int>()
{
    const int half = N / 2;
    if (half > 2)
        return 5;
    else
    {
        static_assert(N < 6, "N is small in this branch");
        return N;
    }
}

void main()
{
    printf("%d %d %d\n", pick<3>(), pick<5>(), pick<9>());
    printf("%d\n", shift(false, 3));
}
