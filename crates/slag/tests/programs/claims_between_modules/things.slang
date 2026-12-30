module things;

// What follows from a claim is what counted for the module that made it.
public namespace decided_where_it_is_claimed
{
    public interface I0 { public int m0(); }
    public interface I2 : I0 { public int m2(); }
    public struct S0 { public int v; public __init() { v = 0; } }
    public extension S0 : I2 { public int m2() { return 5; } public int m0() { return 6; } }
    public int f0<T : I0>(T t) { return t.m0(); }
    public int g2<T : I2>(T t) { return f0(t); }
    public int inside() { return f0(S0()); }
}

// Every module looks at its own extensions first.
public namespace own_extensions_first
{
    public interface I2 { public int m2(); }
    public interface I3 { public int m3(); }
    public struct S1 : I2 { public int v; public __init() { v = 0; } public int m2() { return 9; } }
    public int f3<T : I3>(T t) { return t.m3(); }
    public extension<T> T : I3 where T : I2 { public int m3() { return m2() * 1000 + 3; } }
}

// An extension comes after those from which its condition follows, whoever has it.
public namespace conditions_before_modules
{
    public interface I0 { public int m0(); }
    public interface I1 { public int m1(); }
    public interface I2 : I1 { public int m2(); }
    public interface I3 { public int m3(); }
    public interface I4 : I3 { public int m4(); }
    public struct S2 { public int v; public __init() { v = 0; } }
    public int f0<T : I0>(T t) { return t.m0(); }
}

// What a module looks up in the claim of another one is known before any generic function gets its arguments.
public namespace looked_up
{
    public interface I0 { public int m0(); }
    public interface I1 { public int m1(); }
    public interface I2 : I1 { public int m2(); }
    public interface I3 : I0, I2 { public int m3(); }
    public struct S0 : I3 { public int v; public __init() { v = 0; } public int m3() { return 3; } public int m0() { return 4; } public int m2() { return 5; } }
    public struct S1 : I3 { public int v; public __init() { v = 0; } public int m3() { return 3; } public int m0() { return 4; } public int m2() { return 5; } }
    public int f1<T : I1>(T t) { return t.m1(); }
    public extension<T> T : I1 where T : I0 { public int m1() { return 2; } }
    public int through2<T : I2>(T t) { return f1(t); }
    public int through0<T : I0>(T t) { return f1(t); }
}

// What follows from a claim is looked up again when the program has come to another claim for the same type before.
public namespace replaced
{
    public interface I0 { public int m0(); }
    public interface I1 : I0 { public int m1(); }
    public interface I2 : I0, I1 { public int m2(); }
    public interface I3 { public int m3(); }
    public interface I4 { public int m4(); }
    public struct S1 : I3 { public int v; public __init() { v = 0; } public int m3() { return 10; } }
    public int f0<T : I0>(T t) { return t.m0(); }
    public int f1<T : I1>(T t) { return t.m1(); }
}

// A claim can have an answer that is made of another one of its answers.
public namespace made_of_each_other
{
    public interface I0 { public int m0(); }
    public interface I1 { public int m1(); }
    public interface I2 : I0, I1 { }
    public interface I3 { }
    public interface I4 { }
    public struct S1 : I3 { public int v; public __init() { v = 0; } }
    public int f0<T : I0>(T t) { return t.m0(); }
    public int f1<T : I1>(T t) { return t.m1(); }
    public extension S1 : I4 { }
    public extension<T : I3> T : I1 { public int m1() { return 1; } }
    public extension<T> T : I2 where T : I4 { public int m0() { return 5; } public int m1() { return 6; } }
    public int through<T : I4>(T t) { return f1(t); }
}

// Two claims that need the same answer of a third one come in the order in which the program has asked for that answer.
public namespace waiting_for_one_answer
{
    public interface I0 { }
    public interface I1 : I0 { }
    public interface I2 : I0 { }
    public interface I3 { public int m3(); }
    public struct S0 : I1 { public int v; public __init() { v = 0; } }
    public struct S1 : I1 { public int v; public __init() { v = 0; } }
    public int f3<T : I3>(T t) { return t.m3(); }
}

// It makes no difference to a struct how an argument was proven that its fields do not need.
public namespace not_needed
{
    public interface I0 { }
    public interface I1 : I0 { public int m1(); }
    public interface I2 : I1 { }
    public interface I3 { public int m3(); }
    public interface I4 { public int m4(); }
    public interface I5 : I2 { }
    public struct S0 { public int v; }
    public struct G<T : I1> : I5 { public T t; public int m1() { return t.m1() * 1000 + 17; } }
    public int f3<T : I3>(T t) { return t.m3(); }
    public int f4<T : I4>(T t) { return t.m4(); }
    public extension<T : I0> T : I4 { public int m4() { return 1; } }
    public extension<T : I1> T : I3 { public int m3() { return 3; } }
    public extension<T> T : I3 where T : I5 { public int m3() { return 5; } }
}
