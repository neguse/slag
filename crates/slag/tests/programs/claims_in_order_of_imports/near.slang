module near;
public interface I1 { public int m1(); }
public interface I2 { public int m2(); }
public interface I3 { public int m3(); }
public struct S0 { public int v; public __init() { v = 0; } }
public int f1<T : I1>(T t) { return t.m1(); }
public extension<T : I3> T : I1 { public int m1() { return m3() * 1000 + 1; } }
public extension S0 : I2 { public int m2() { return 3; } }
