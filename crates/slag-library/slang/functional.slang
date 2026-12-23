// Operations that call a function for every element of an array, a vector or a matrix.
//
// Declarations and bodies are those of upstream. Only the results of arrays are made in loops here, like those of vectors.

[ExperimentalModule]
module functional;

public extension<T, let N : int> Array<T, N>
{
    [ForceInline]
    public Array<U, N> map<U, F : IFunc<U, T>>(F function)
    {
        static_assert(N != int.maxValue, "map requires an array with a statically known length");
        Array<U, N> result;
        [ForceUnroll]
        for (int index = 0; index < N; ++index)
            result[index] = function(this[index]);
        return result;
    }

    [ForceInline]
    public Array<U, N> map<U>(functype(T) -> U function)
    {
        static_assert(N != int.maxValue, "map requires an array with a statically known length");
        Array<U, N> result;
        [ForceUnroll]
        for (int index = 0; index < N; ++index)
            result[index] = function(this[index]);
        return result;
    }

    [ForceInline]
    public static This generate<F : IFunc<T, int>>(F elementAt)
    {
        static_assert(N != int.maxValue, "generate requires an array with a statically known length");
        This result;
        [ForceUnroll]
        for (int index = 0; index < N; ++index)
            result[index] = elementAt(index);
        return result;
    }

    [ForceInline]
    public __init<F : IFunc<T, int>>(F elementAt)
    {
        this = This.generate(elementAt);
    }
}

public extension<T, let N : int> vector<T, N>
{
    [ForceInline]
    public vector<U, N> map<U, F : IFunc<U, T>>(F function)
    {
        vector<U, N> result;
        [ForceUnroll]
        for (int index = 0; index < N; ++index)
            result[index] = function(this[index]);
        return result;
    }
    [ForceInline]
    public vector<U, N> map<U>(functype(T) -> U function)
    {
        vector<U, N> result;
        [ForceUnroll]
        for (int index = 0; index < N; ++index)
            result[index] = function(this[index]);
        return result;
    }
    [ForceInline]
    public static This generate<F : IFunc<T, int>>(F elementAt)
    {
        This result;
        [ForceUnroll]
        for (int index = 0; index < N; ++index)
            result[index] = elementAt(index);
        return result;
    }
    [ForceInline]
    public __init<F : IFunc<T, int>>(F elementAt)
    {
        this = This.generate(elementAt);
    }
}
public extension<T, let R : int, let C : int, let L : MatrixLayoutMode> matrix<T, R, C, L>
{
    [ForceInline]
    public matrix<U, R, C, L> map<U, F : IFunc<U, T>>(F function)
    {
        matrix<U, R, C, L> result;
        [ForceUnroll]
        for (int row = 0; row < R; ++row)
        {
            [ForceUnroll]
            for (int column = 0; column < C; ++column)
                result[row][column] = function(this[row][column]);
        }
        return result;
    }
    [ForceInline]
    public matrix<U, R, C, L> map<U>(functype(T) -> U function)
    {
        matrix<U, R, C, L> result;
        [ForceUnroll]
        for (int row = 0; row < R; ++row)
        {
            [ForceUnroll]
            for (int column = 0; column < C; ++column)
                result[row][column] = function(this[row][column]);
        }
        return result;
    }
    [ForceInline]
    public static This generate<F : IFunc<T, int, int>>(F elementAt)
    {
        This result;
        [ForceUnroll]
        for (int row = 0; row < R; ++row)
        {
            [ForceUnroll]
            for (int column = 0; column < C; ++column)
                result[row][column] = elementAt(row, column);
        }
        return result;
    }
    [ForceInline]
    public __init<F : IFunc<T, int, int>>(F elementAt)
    {
        this = This.generate(elementAt);
    }
}
