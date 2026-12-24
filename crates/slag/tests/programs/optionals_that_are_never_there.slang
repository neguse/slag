// Reading the value of an optional that is always `none` is an error, but not where a condition keeps the program from it.
Optional<int> nothing() { return none; }
int leaves_early() { let o = nothing(); if (!o.hasValue) return 1; return o.value; }
int compares() { let o = nothing(); if (o == none) return 2; return o.value; }
int compares_the_other_way() { let o = nothing(); if (none != o) return o.value; return 3; }
int asks_both() { let o = nothing(); return o.hasValue && o.value > 3 ? o.value : 4; }
int in_a_loop()
{
    let o = nothing();
    int sum = 5;
    for (int i = 0; i < 4; i++)
    {
        if (o == none) continue;
        sum += o.value;
    }
    return sum;
}

[Differentiable]
float scaled<let has_factor : bool>(no_diff Conditional<float, has_factor> factor, float x)
{
    if (let f = factor.get()) return f * x;
    return x;
}
float slope<let has_factor : bool>()
{
    Conditional<float, has_factor> factor = 3.0;
    return fwd_diff(scaled<has_factor>)(factor, diffPair(2.0, 1.0)).d;
}

void main()
{
    printf("%d %d %d %d %d\n", leaves_early(), compares(), compares_the_other_way(), asks_both(), in_a_loop());
    printf("%.1f %.1f\n", slope<true>(), slope<false>());
}
