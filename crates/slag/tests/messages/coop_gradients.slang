// What cooperative vectors and the module for numbers can do, but not with a derivative.

import slang.numerics.differentiable;

ByteAddressBuffer matrix;

typedef CoopVec<float, 2> V;
typedef CoopVecComponentType Kind;

[Differentiable]
V one_number(float x) { return V(x); }

[Differentiable]
CoopVec<double, 2> other_numbers(V x) { return CoopVec<double, 2>(x); }

[Differentiable]
V times_a_number(V x, float y) { return x * y; }

[Differentiable]
V product(V x)
{
    return coopVecMatMul<float, 2, 2>(x, Kind::Float32, matrix, 0, Kind::Float32, CoopVecMatrixLayout::RowMajor, false, 8);
}

[Differentiable]
T sum<T : IDifferentiableFractional>(T x, T y)
{
    T z = x;
    z += y;
    return z;
}

[Differentiable]
T next<T : IDifferentiableFractional>(T x)
{
    T z = x;
    return ++z;
}

[Differentiable]
V without_loss(V x, float y)
{
    V z = no_diff V(y);
    z += x;
    z = V(y, y) * V(x);
    z += no_diff(x * 2.0);
    return z;
}
