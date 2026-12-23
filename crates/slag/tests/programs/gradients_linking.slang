// Derivatives of code that leaves types, a number of repetitions and a function to another module.
import shades;
import surfaces;

[Differentiable]
float curved(float x) { return curve(x) * x; }
[Differentiable]
float all(Many<Glossy, 2> m, float x) { return m.shade(x) * x; }

void main()
{
    var one = diffPair(1.5, 1.0);
    var x = diffPair(1.5);
    Shown m = {};
    m.fill(2, 3);
    var pm = diffPair(m);
    bwd_diff(twice)(pm, x, 1.0);
    printf("%f %f\n", fwd_diff(twice)(diffPair(m), one).d, x.d);

    Turner k = {};
    k.fill(4);
    bwd_diff(turned)(k, x, 1.0);
    printf("%f %f\n", fwd_diff(turned)(k, one).d, x.d);

    Holder h = { m, 2 };
    var ph = diffPair(h);
    bwd_diff(held)(ph, x, 1.0);
    printf("%f %f %f\n", fwd_diff(held)(diffPair(h), one).d, x.d, ph.d.w);

    bwd_diff(power)(x, 1.0);
    printf("%f %f\n", fwd_diff(power)(one).d, x.d);
    bwd_diff(curved)(x, 1.0);
    printf("%f %f\n", fwd_diff(curved)(one).d, x.d);
    bwd_diff(curve)(x, 1.0);
    printf("%f %f\n", fwd_diff(curve)(one).d, x.d);

    Many<Glossy, 2> n = {};
    n.fill(1, 0.5);
    var pn = diffPair(n);
    bwd_diff(all)(pn, x, 1.0);
    printf("%f %f\n", fwd_diff(all)(diffPair(n), one).d, x.d);

    printf("%f %f\n", slope(1.5), slopeBack(1.5));
    printf("%f\n", fwd_diff(hill)(one).d);

    Blend s = {};
    s.x = 3;
    s.k = 2;
    s.y = float2(5, 7);
    Blend.Differential d = mixBack(s, 4);
    printf("%f %f %f %f\n", mixForward(s, 4), d.x, d.y.x, d.y.y);
    Couple<float> t = { 2, 3 };
    var pt = diffPair(t);
    bwd_diff(join<float>)(pt, 1.0);
    printf("%f %f\n", pt.d.a, pt.d.b);
}
