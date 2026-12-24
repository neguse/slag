// What `for ... in` takes.
int sum(int list[3], int count)
{
    int total = 0;
    for (int x in list) total += x;
    for (x in count) total += x;
    for (x in list) x += 1;
    return total;
}
int named(int list[3])
{
    int total = 0;
    for (let x in list) total += x;
    return total;
}
