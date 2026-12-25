// What a function does counts, wherever the code for it stands.
module capabilities_added_up;

[require(hlsl)]
internal int onlyHlsl() { return 1; }

internal struct Part
{
    internal int v;
    [require(hlsl)]
    internal __init() { v = 1; }
}
[require(hlsl)]
internal struct Special { internal int v; }
internal struct Holder { internal Special special; internal int more; }

[require(spirv)]
public int inALambda()
{
    let f = (int x) => x + onlyHlsl();
    return f(1);
}
[require(spirv)]
public int inAnInnerLambda()
{
    let f = (int x) => { let g = (int y) => y + onlyHlsl(); return g(x); };
    return f(1);
}
// Nobody calls the lambda.
[require(spirv)]
public int notCalled()
{
    let f = (int x) => x + onlyHlsl();
    return 1;
}
[require(spirv)]
public int fixedValue()
{
    static const int v = onlyHlsl();
    return 1;
}
[require(spirv)]
public int typeOfAField() { Holder h = {}; return h.more; }

public struct WithValue
{
    internal int v = onlyHlsl();
    internal int w;
    [require(spirv)]
    public __init() { w = 1; }
}
public struct WithPart
{
    internal Part part;
    internal int w;
    [require(spirv)]
    public __init(int x) { w = x; }
}

// Whoever calls something through an interface can only rely on what the interface says.
internal interface IThing
{
    int size() { return onlyHlsl(); }
    [require(hlsl)]
    int special();
}
[require(spirv)]
internal int measure<T : IThing>(T t) { return t.size(); }
[require(spirv)]
public int ask<T : IThing>(T t) { return t.special(); }

// Nobody outside of the module sees that these two contradict themselves, so it is reported where they are used.
[require(spirv)]
internal int torn() { return onlyHlsl(); }
internal int between() { return torn(); }
[require(spirv)]
public int usesTorn() { return between(); }
[require(spirv)]
internal struct Marked
{
    internal int v = onlyHlsl();
    internal __init() {}
}
[require(spirv)]
public int makesTorn() { Marked m = {}; return m.v; }
