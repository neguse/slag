// The arguments of an attribute at a variable of a function are calculated where the variable is declared.
[__AttributeUsage(_AttributeTargets.Var)]
struct RangeAttribute { int from; float to; };

static const int count = 3;

void main()
{
    const int first = 2;
    [Range(first + count, 1.5)] float right = 1;
    [Range("one", 1.5)] float text = 1;
    [Range(unknown, 1.5)] float missing = 1;
    [Range(1)] float few = 1;
    for (int i = 0; i < 3; i++)
    {
        const int second = 4;
        [Range(second, 0.5)] let inner = i;
        struct Part { [Range(count, 2)] int size; };
        [KnownBuiltin(4)] Part part = { inner };
    }
    [Nobody(first)] int ignored = 1;
}
