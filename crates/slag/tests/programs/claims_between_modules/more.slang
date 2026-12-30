module more;
import things;

public namespace own_extensions_first
{
    public extension<T : I2> T : I3 { public int m3() { return m2() * 1000 + 2; } }
    public int inside() { return f3(S1()); }
}

public namespace conditions_before_modules
{
    public extension S2 : I4 { public int m4() { return 16; } public int m3() { return 18; } }
    public extension<T : I4> T : I0 { public int m0() { return 4; } }
}

public namespace replaced
{
    public extension S1 : I4 { public int m4() { return 14; } }
    public extension<T : I3> T : I1 { public int m1() { return 1; } public int m0() { return m3() * 1000 + 2; } }
    public extension<T> T : I2, I0 where T : I4 { public int m2() { return m4() * 1000 + 4; } public int m0() { return 5; } public int m1() { return 6; } }
    public int through<T : I4>(T t) { return f1(t); }
}

public namespace made_of_each_other
{
    public extension S1 : I2 { }
    public extension<T> T : I0 where T : I1 { public int m0() { return m1() * 1000 + 9; } }
}

public namespace waiting_for_one_answer
{
    public extension<T> T : I3 where T : I0 { public int m3() { return 4; } }
    public extension<T : I1> T : I2 { public int m2() { return 1; } }
    public int through<T : I2>(T t) { return f3(t); }
}

public namespace not_needed
{
    public extension S0 : I5 { public int m1() { return 9; } }
}
