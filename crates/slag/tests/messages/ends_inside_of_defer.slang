int count(int n)
{
    int total = 0;
    for (int i = 0; i < n; i++)
    {
        defer
        {
            if (i == 2) break;
            if (i == 1) continue;
            total += 1;
        }
        total += i;
    }
    return total;
}
