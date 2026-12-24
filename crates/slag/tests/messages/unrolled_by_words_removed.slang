#lang slang 202c
// The older form of a loop that the compiler repeats is no longer there.
int sum()
{
    int total = 0;
    $for (i in Range(0, 3)) total += i;
    return total;
}
