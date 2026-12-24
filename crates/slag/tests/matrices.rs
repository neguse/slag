//! Cooperative matrices and tensors in whole programs that the interpreter runs.
//!
//! Upstream has them only for devices, so the expected numbers are calculated by hand.

mod common;

use common::run_source;

/// `main` runs on one thread, which holds all numbers of each matrix.
#[test]
fn one_thread_can_hold_whole_matrices() {
    let printed = run_source(
        r#"using namespace linalg;
typealias Mat<T : ICoopElement, let M : int, let N : int> = CoopMat<T, MemoryScope.Subgroup, M, N, CoopMatMatrixUse.MatrixAccumulator>;
void show<T : ICoopElement, let M : int, let N : int, let R : CoopMatMatrixUse>(CoopMat<T, MemoryScope.Subgroup, M, N, R> m)
{
    float[M * N] all;
    let numbers = CoopMat<float, MemoryScope.Subgroup, M, N, R>(m);
    for (int i = 0; i < m.getCount(); ++i) all[i] = numbers[i];
    for (int r = 0; r < M; ++r)
    {
        for (int c = 0; c < N; ++c) printf("%g ", all[r * N + c]);
        printf("| ");
    }
    printf("\n");
}
float larger(float x, float y) { return max(x, y); }
float add(float x, float y) { return x + y; }
float place(uint row, uint column, float x) { return row * 10 + column + x * 100; }
float both(uint row, uint column, float x, float y) { return x * y + row; }
struct Scaled : IFunc<float, uint, uint, float>
{
    float by;
    float operator()(uint row, uint column, float x) { return x * by + column; }
}
groupshared float numbers[32];
void main()
{
    for (int i = 0; i < 32; ++i) numbers[i] = i + 1;
    let a = Mat<float, 2, 4>.Load<CoopMatMatrixLayout.RowMajor>(numbers, 0, 4);
    let b = Mat<float, 2, 4>.Load<CoopMatMatrixLayout.ColumnMajor>(numbers, 1, 2);
    show(a);
    show(b);
    show(a + b);
    show(a * b - a / Mat<float, 2, 4>(2));
    show(-a * 3);
    show(a.Transpose());
    show(Mat<int, 2, 4>(a / Mat<float, 2, 4>(2)));
    printf("%d %d %d\n", a == a, a == b, a < b);
    show(a.ReduceRow<2>(larger));
    show(a.ReduceColumn<3>(add));
    show(a.ReduceRowAndColumn<1, 2>(add));
    show(a.Reduce2x2(add));
    show(a.MapElement(place));
    show(a.MapElement(Scaled(0.5)));
    show(makeTuple(a, b).MapElement(both));
    a.Store<CoopMatMatrixLayout.ColumnMajor>(numbers, 20, 3);
    printf("%g %g %g %g %g\n", numbers[20], numbers[21], numbers[22], numbers[23], numbers[30]);
}"#,
    );
    let expected = "\
1 2 3 4 | 5 6 7 8 | \n\
2 4 6 8 | 3 5 7 9 | \n\
3 6 9 12 | 8 11 14 17 | \n\
1.5 7 16.5 30 | 12.5 27 45.5 68 | \n\
-3 -6 -9 -12 | -15 -18 -21 -24 | \n\
1 5 | 2 6 | 3 7 | 4 8 | \n\
0 1 1 2 | 2 3 3 4 | \n\
1 0 1\n\
4 4 | 8 8 | \n\
6 8 10 12 | 6 8 10 12 | 6 8 10 12 | \n\
36 36 | \n\
14 22 | \n\
100 201 302 403 | 510 611 712 813 | \n\
0.5 2 3.5 5 | 2.5 4 5.5 7 | \n\
2 8 18 32 | 16 31 50 73 | \n\
1 5 23 2 8\n";
    assert_eq!(printed, expected);
}

#[test]
fn products_can_stop_at_the_ends_of_their_range() {
    let printed = run_source(
        r#"using namespace linalg;
void main()
{
    int8_t small[4] = { 100, -100, 50, 1 };
    typealias Left = CoopMat<int8_t, MemoryScope.Subgroup, 1, 4, CoopMatMatrixUse.MatrixA>;
    typealias Right = CoopMat<int8_t, MemoryScope.Subgroup, 4, 1, CoopMatMatrixUse.MatrixB>;
    typealias Sum = CoopMat<int16_t, MemoryScope.Subgroup, 1, 1, CoopMatMatrixUse.MatrixAccumulator>;
    let a = Left.LoadCoherent<CoopMatMatrixLayout.RowMajor>(&small[0], 0, 4, MemoryScope.Workgroup);
    let b = Right.Load<CoopMatMatrixLayout.RowMajor>(&small[0], 0, 1);
    printf("%d %d\n", (int)coopMatMulAdd<int16_t, false>(a, b, Sum(20000))[0], (int)coopMatMulAdd<int16_t, true>(a, b, Sum(20000))[0]);
    let c = CoopMat<int8_t, MemoryScope.Subgroup, 1, 4, CoopMatMatrixUse.MatrixAccumulator>(a);
    (c + c).StoreCoherent<CoopMatMatrixLayout.ColumnMajor>(&small[0], 0, 1, MemoryScope.Workgroup);
    printf("%d %d %d %d\n", (int)small[0], (int)small[1], (int)small[2], (int)small[3]);
    printf("%d %d %d\n", a.GetRowCount(), a.GetColumnCount(), Left.GetLength());
}"#,
    );
    assert_eq!(printed, "-23035 32767\n-56 56 100 2\n1 4 4\n");
}

#[test]
fn threads_share_a_matrix() {
    let printed = run_source(
        r#"using namespace linalg;
typealias Mat = CoopMat<float, MemoryScope.Subgroup, 2, 4, CoopMatMatrixUse.MatrixAccumulator>;
groupshared float shown[64];
groupshared uint blocks[8];
void show(Mat m, uint row)
{
    AllMemoryBarrierWithGroupSync();
    m.Store<CoopMatMatrixLayout.RowMajor>(shown, 0, 4);
    AllMemoryBarrierWithGroupSync();
    if (row == 0)
        printf("%g %g %g %g | %g %g %g %g\n", shown[0], shown[1], shown[2], shown[3], shown[4], shown[5], shown[6], shown[7]);
}
float add(float x, float y) { return x + y; }
[numthreads(4, 1, 1)]
void main(uint3 id : SV_GroupThreadID)
{
    for (int i = 0; i < 8; ++i) blocks[i] = 0x01020304 * (i + 1);
    Mat m;
    for (int i = 0; i < m.getCount(); ++i) m[i] = id.x * m.getCount() + i;
    show(m, id.x);
    show(m.ReduceRow<4>(add), id.x);
    let left = CoopMat<float, MemoryScope.Subgroup, 2, 2, CoopMatMatrixUse.MatrixA>(2.0);
    let right = CoopMat<float, MemoryScope.Subgroup, 2, 4, CoopMatMatrixUse.MatrixB>(m);
    show(coopMatMulAdd<float, false>(left, right, m), id.x);
}"#,
    );
    let expected = "\
0 1 2 3 | 4 5 6 7\n\
6 6 6 6 | 22 22 22 22\n\
8 13 18 23 | 12 17 22 27\n";
    assert_eq!(printed, expected);
}

#[test]
fn matrices_come_from_parts_of_tensors() {
    let printed = run_source(
        r#"using namespace linalg;
typealias Mat = CoopMat<float, MemoryScope.Subgroup, 2, 4, CoopMatMatrixUse.MatrixAccumulator>;
RWStructuredBuffer<uint> input;
groupshared float shown[8];
void show(Mat m)
{
    m.Store<CoopMatMatrixLayout.RowMajor>(shown, 0, 4);
    printf("%g %g %g %g | %g %g %g %g\n", shown[0], shown[1], shown[2], shown[3], shown[4], shown[5], shown[6], shown[7]);
}
// Each block is a word with four numbers of eight bits.
float byteOf(uint* block, uint at[2], uint inside[2])
{
    return ((*block >> (8 * inside[1])) & 0xff) + 1000 * at[0] + 100 * at[1];
}
void main()
{
    uint words[4] = { 0x04030201, 0x08070605, 0x0c0b0a09, 0x100f0e0d };
    TensorLayout<2, CoopMatClampMode.Constant> empty;
    let tensor = empty.BlockSize(1, 4).Dimension(2, 8).ClampValue(asuint(0.5));
    show(Mat.Load<uint>(&words[0], Mat(0), tensor, byteOf));
    show(Mat.Load<uint>(&words[0], Mat(0), tensor.Slice(0, 2, 2, 4), byteOf));
    show(Mat.Load<uint>(&words[0], Mat(0), tensor.Slice(1, 2, 6, 4), byteOf));
    TensorView<2, false, 1, 0> turned;
    show(Mat.Load<uint>(&words[0], Mat(-1), tensor.Slice(0, 2, 1, 4), turned.Clip(0, 1, 0, 4), byteOf));
    float plain[16];
    for (int i = 0; i < 16; ++i) plain[i] = i;
    TensorLayout<2, CoopMatClampMode.Repeat> other;
    let round = other.Dimension(4, 4);
    show(Mat.Load(&plain[0], Mat(0), round.Slice(3, 2, 2, 4)));
    TensorView<2, true, 0, 1> wide;
    show(Mat.Load(&plain[0], Mat(0), round, wide.Dimension(2, 4).Stride(4, 2)));
    let m = Mat.Load(&plain[0], Mat(0), round);
    m.Store(&plain[0], round.Slice(1, 2, 0, 4), turned);
    printf("%g %g %g %g %g %g\n", plain[3], plain[4], plain[5], plain[6], plain[7], plain[8]);
}"#,
    );
    let expected = "\
1 2 3 4 | 105 106 107 108\n\
3 4 105 106 | 1011 1012 1113 1114\n\
1115 1116 0.5 0.5 | 0.5 0.5 0.5 0.5\n\
2 1010 3 1011 | -1 -1 -1 -1\n\
14 15 12 13 | 2 3 0 1\n\
0 2 4 6 | 4 6 8 10\n\
3 0 2 4 6 1\n";
    assert_eq!(printed, expected);
}
