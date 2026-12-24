// Labels name the loop or the `switch` that `break` leaves.
int first(int list[8], int wanted)
{
    int found = -1;
outer:
    for (int i = 0; i < 4; i++)
    {
        for (int j = 0; j < 2; j++)
        {
            if (list[i * 2 + j] == 0) continue outer;
            if (list[i * 2 + j] == wanted) { found = i; break outer; }
            if (j > i) break inner;
        }
    }
block:
    {
        if (found < 0) break block;
        found++;
    }
    return found;
}
