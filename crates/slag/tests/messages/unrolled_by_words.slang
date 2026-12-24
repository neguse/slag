#lang slang 2025
// The older form of a loop that the compiler repeats.
int sum()
{
    int total = 0;
    $for (i in Range(0, 3)) total += i;
    return total;
}
