module more;
import things;

public int first<T : I0>(T t) { W<T> w = {}; V<T> v = make2(t); return part2(v) + w.k; }
public int second<T : I0 & I2>(T t)
{
    U<T> u = { t, 5 };
    U<T> v = make0(t);
    W<T> w = {};
    return part0(u) * 10 + part0(v) + w.k;
}
