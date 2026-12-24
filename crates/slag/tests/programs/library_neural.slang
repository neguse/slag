// Small networks of the module `slang.neural` in a single thread: their results, and how these change with weights and inputs.

import slang.neural;

typealias In = InlineVector<float, 3>;
typealias Hidden = InlineVector<float, 4>;
typealias Out = InlineVector<float, 2>;
typealias Address = PointerAddress<float>;
typealias First = FFLayer<float, In, Hidden, LinearLayout, LeakyReLU<float>>;
typealias Second = FFLayer<float, Hidden, Out, LinearLayout, Sigmoid<float>, false>;

[Differentiable]
Out network(In input, Address weights)
{
    let hidden = First(LeakyReLU<float>(0.5)).eval<Address>(input, weights);
    return Second().eval<Address>(hidden, weights.getOffset(First.nextOffset(0)));
}

void show<V : IVector<float>>(V v)
{
    for (int i = 0; i < V.Size; i++)
        printf("%.4f ", v[i]);
    printf("\n");
}

[Differentiable]
Hidden activated<A : IActivation<float>>(Hidden x, no_diff A a) { return a.eval<Hidden>(x); }

void activate<A : IActivation<float>>(A a)
{
    float numbers[] = { -2, -0.25, 0, 0.75 };
    var x = diffPair(Hidden(numbers));
    show(a.eval<Hidden>(x.p));
    bwd_diff(activated<A>)(x, a, Hidden(1.0f));
    show(x.d);
}

void main()
{
    printf("%d %d %d %d\n", First.ParameterCount, First.StorageSize, Second.ParameterCount, Second.nextOffset(100));
    printf("%d\n", FFLayer<float, In, Out, OptimalLayout, ReLU<float>>.StorageSize);

    float weights[24];
    float changes[24];
    for (int i = 0; i < 24; i++)
    {
        weights[i] = ((i * 7) % 11 - 5) * 0.25;
        changes[i] = 0;
    }
    float data[] = { 1, -2, 0.5 };
    let input = In(data);
    show(network(input, Address(&weights[0])));

    var x = diffPair(input);
    bwd_diff(network)(x, DifferentialPtrPair<Address>(Address(&weights[0]), Address(&changes[0])), Out(1.0f));
    show(x.d);
    for (int i = 0; i < 24; i++)
        printf("%.4f%s", changes[i], i % 8 == 7 ? "\n" : " ");

    activate(IdentityActivation<float>());
    activate(ReLU<float>());
    activate(LeakyReLU<float>());
    activate(Sigmoid<float>());
    activate(TanhActivation<float>());
    activate(ExpActivation<float>());
    activate(SineActivation<float>());
    activate(SiLU<float>());
    activate(QuickGELU<float>());
}
