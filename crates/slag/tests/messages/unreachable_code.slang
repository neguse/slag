// Statements that no way through the function leads to.
int after_return(int x)
{
    return x;
    x++;
    return x;
}
int after_a_jump(int x)
{
    for (int i = 0; i < 4; i++)
    {
        if (i == x)
        {
            break;
            x = 2;
        }
        continue;
        x = 3;
    }
    return x;
}
int before_the_first_case(int x)
{
    switch (x)
    {
        struct Local { int a; } l;
        l.a = 1;
    case 0:
        return 1;
    default:
        return 2;
    }
}
int in_a_nested_block(int x)
{
    {
        return x;
    }
    const int y = 1;
    return y;
}
// A type does nothing, so it may stand anywhere.
int only_a_type(int x)
{
    return x;
    struct Later { int a; }
}
