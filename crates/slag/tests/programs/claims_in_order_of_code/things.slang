module things;

public interface I0 { int m0(); }
public interface I1 : I0 { }
public interface I2 { int m2(); }
public struct A : I1 { public int v; public int m0() { return 6; } }
public struct B : I0 { public int v; public int m0() { return 7; } }
public int f2<T : I2>(T t) { return t.m2(); }
public struct U<T : I0> { public T t; public int k; public int get() { return k; } }
public struct V<T : I2> { public T t; public int k; public int get() { return k; } }
public struct W<T : I2> { public int k; }
public int part0<T : I0>(U<T> u) { return u.get(); }
public int part2<T : I2>(V<T> v) { return v.get(); }
public U<T> make0<T : I0>(T t) { return { t, 1 }; }
public V<T> make2<T : I2>(T t) { return { t, 2 }; }
public extension<T : I0> T : I2 { public int m2() { return 3; } }
