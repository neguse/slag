// Upstream never looks at some code when it adds up what functions need. What only slag finds there is a warning.
module capabilities_overlooked;

[require(hlsl)]
internal int onlyHlsl() { return 1; }

internal struct Part
{
    internal int v;
    [require(hlsl)]
    internal __init() { v = 1; }
}
internal struct Whole { internal Part part; internal int more; }
internal struct Value { internal int v = onlyHlsl(); }
internal struct Pair { internal int a; internal int b; }
[require(hlsl)]
internal struct Special { internal int v; }
internal struct Holder { internal Special special; internal int more; }

internal interface IThing
{
    int size() { return onlyHlsl(); }
}
internal struct Thing : IThing {}

internal int sum(int a, int b = onlyHlsl()) { return a + b; }

[require(spirv)]
public int declaredTogether() { int a = onlyHlsl(), b = 2; return a + b; }
[require(spirv)]
public int inATuple() { return makeTuple(onlyHlsl(), 2)._0; }
[require(spirv)]
public int leftOut() { return sum(1); }
[require(spirv)]
public int implied() { Whole w = {}; return w.more; }
[require(spirv)]
public int startOfAField() { Value v = {}; return v.v; }
[require(spirv)]
public int withoutBraces() { Holder h = { 1, 2 }; return h.more; }
[require(spirv)]
public int fromTheInterface() { Thing t = {}; return t.size(); }

// Upstream sees one of the two uses, wherever it stands.
[require(spirv)]
public int hiddenFirst() { int a = onlyHlsl(), b = 2; return a + b + onlyHlsl(); }
[require(spirv)]
public int hiddenLast() { int c = onlyHlsl(); int a = onlyHlsl(), b = 2; return a + b + c; }
