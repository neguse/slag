#lang 2026
// Functions that calculate the dimensions of a tensor while the program is compiled.
struct Tensor<let each D : int> { int x; }

Tensor<__shapeConcat((2, 3), (2, 3, 4), 0)> ranks;
Tensor<__shapePermute((2, 3, 4), (0, 1))> lengths;
Tensor<__shapePermute((2, 3, 4), (0, 1, 3))> range;

int calculated(int n) { Tensor<__shapeConcat((2, n), (2, 3), 0)> joined; return joined.x; }

// Only the caller knows this axis, and still it cannot fit.
int unknown<let Axis : int>()
{
    Tensor<__shapeConcat((16, 32), (8, 64), Axis)> joined;
    Tensor<__shapePermute((2, 3), (Axis, Axis))> turned;
    return joined.x + turned.x;
}
