// Cooperative vectors: how they are made, computed with and taken apart.

void show<let N : int>(NativeString name, CoopVec<float, N> v)
{
    printf("%s:", name);
    for (int i = 0; i < v.getCount(); i++)
        printf(" %g", v[i]);
    printf("\n");
}

struct Layer
{
    CoopVec<float, 3> weights;
    float bias;
    [mutating] void grow(float by) { weights = weights * by; weights[1] += bias; }
}

void change(inout CoopVec<float, 3> v, out CoopVec<int, 3> whole)
{
    v = v + CoopVec<float, 3>(0.5);
    whole = CoopVec<int, 3>(v);
}

interface IActivation { static CoopVec<float, N> run<let N : int>(CoopVec<float, N> x); }
struct Relu : IActivation { static CoopVec<float, N> run<let N : int>(CoopVec<float, N> x) { return max(x, CoopVec<float, N>(0.0)); } }
struct Leaky : IActivation { static CoopVec<float, N> run<let N : int>(CoopVec<float, N> x) { return max(x, x * 0.25); } }
CoopVec<float, N> twice<A : IActivation, let N : int>(CoopVec<float, N> x) { return A.run<N>(A.run<N>(x)); }

void main()
{
    let a = CoopVec<float, 5>(1.0, 2.0, 3.0, 4.0, 5.0);
    let b = CoopVec<float, 5>(2.0);
    CoopVec<float, 5> zero;
    show("made", a);
    show("one number", b);
    show("nothing", zero);
    show("sum", a + b);
    show("difference", a - b);
    show("product", a * b);
    show("quotient", a / b);
    show("remainder", a % b);
    show("negative", -a);
    show("scaled", a * 3.0);
    show("scaled from the left", 0.5 * a);

    show("smaller", min(a, CoopVec<float, 5>(3.0)));
    show("larger", max(a, CoopVec<float, 5>(3.0)));
    show("between", clamp(a, CoopVec<float, 5>(2.0), CoopVec<float, 5>(4.0)));
    show("step", step(CoopVec<float, 5>(3.0), a));
    show("fma", fma(a, b, a));

    // Numbers of another kind.
    let whole = CoopVec<int, 5>(a * 1.5);
    printf("whole: %d %d %d %d %d\n", whole[0], whole[1], whole[2], whole[3], whole[4]);
    show("and back", CoopVec<float, 5>(whole / CoopVec<int, 5>(2)));

    // Elements by constants and by variables.
    var c = a;
    c[0] = 10.0;
    for (int i = 1; i < 5; i++)
        c[i] = c[i - 1] + a[i];
    show("changed", c);
    c.fill(7.0);
    show("filled", c);
    c.copyFrom(whole);
    show("copied", c);
    show("replicated", CoopVec<float, 5>.replicate(1.5));

    printf("order: %d %d %d %d\n", int(a.equals(a)), int(a.equals(b)), int(a.lessThan(b)), int(b.lessThan(a)));

    // In structs, arrays and arguments.
    Layer layer = { CoopVec<float, 3>(1.0, 2.0, 3.0), 0.25 };
    layer.grow(2.0);
    show("layer", layer.weights);
    CoopVec<int, 3> rounded;
    change(layer.weights, rounded);
    show("shifted", layer.weights);
    printf("rounded: %d %d %d\n", rounded[0], rounded[1], rounded[2]);
    CoopVec<float, 3> rows[2] = { layer.weights, CoopVec<float, 3>(1.0) };
    for (int i = 0; i < 2; i++)
        show("row", rows[i] + rows[1 - i]);

    show("relu", twice<Relu>(CoopVec<float, 4>(-1.0, 0.0, 1.0, -8.0)));
    show("leaky", twice<Leaky>(CoopVec<float, 4>(-1.0, 0.0, 1.0, -8.0)));
}
