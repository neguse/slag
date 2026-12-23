// Fields that others do not see, and that nothing sets where a struct is made without a constructor.
public struct Counter { internal int count; public int step = 1; }
public struct Guarded { private int secret = 3; public int open; }
public struct Careful
{
    private int secret;
    public int open;
    public __init(int o) { secret = 0; open = o; }
}
public struct Unused { private int secret; public int open; }

int make()
{
    Counter c = {};
    Guarded g = { 2 };
    Careful f = Careful(1);
    return c.step + g.open + f.open;
}
