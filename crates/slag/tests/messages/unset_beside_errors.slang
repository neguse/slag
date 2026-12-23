// A wrong index changes nothing about what a function sets, so both mistakes are worth telling at once.
int wrong_index()
{
    int a[3];
    int b = a[1];
    return b + a[3];
}
