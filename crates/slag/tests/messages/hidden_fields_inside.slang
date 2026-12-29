// Fields that others do not see, in a base and inside of a field, of structs that are made without a constructor.
public struct Counter { internal int count; public int step = 1; }
public struct Total : Counter { public int sum; }
public struct Meter { Counter counter; int limit = 3; }

int make()
{
    Total t = {};
    Meter m = {};
    return t.sum + m.limit + m.counter.step;
}
