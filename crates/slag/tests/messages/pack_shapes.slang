#lang 2026

// Dimensions that are only known when the generic function has its arguments.

struct Tensor<let each D : int> { int x; }

Tensor<__shapeConcat(A, B, Axis)> concat<let Axis : int, let each A : int, let each B : int>(Tensor<A> a, Tensor<B> b)
{
    Tensor<__shapeConcat(A, B, Axis)> r = {};
    return r;
}

int join<let Axis : int, let each A : int, let each B : int>(Tensor<A> a, Tensor<B> b)
{
    return concat<Axis>(a, b).x;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Tensor<2, 3> a = {};
    Tensor<2, 4> b = {};
    printf("%d %d\n", join<1>(a, b), join<0>(a, b));
}
