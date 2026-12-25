// Matrices that lie in memory row by row and column by column meet in every operator.
void show<let L : MatrixLayoutMode>(matrix<float, 2, 3, L> m)
{
    printf("%g %g %g | %g %g %g\n", m[0][0], m[0][1], m[0][2], m[1][0], m[1][1], m[1][2]);
}
void show<let L : MatrixLayoutMode>(matrix<int, 2, 3, L> m) { show(float2x3(float3(m[0]), float3(m[1]))); }
void show<let L : MatrixLayoutMode>(matrix<bool, 2, 3, L> m) { show(float2x3(float3(m[0]), float3(m[1]))); }
struct Holder
{
    row_major float2x3 rows;
    column_major float2x3 columns;
};
column_major float2x3 in_columns(row_major float2x3 m) { return m; }
void add_one(inout row_major float2x3 m) { m[0][1] += 1; }
void numbers(row_major float2x3 r, column_major float2x3 c)
{
    show(r + c);
    show(c - r);
    show(r * c);
    show(c / r);
    show(r % c);
    show(r < c);
    show(c >= r);
    show(r == c);
    show(c != r);
    show(fmod(c, r));
    show(lerp(r, c, r));
    r += c;
    show(r);
    c -= r;
    show(c);
    c *= r;
    show(c);
}
void integers(row_major int2x3 r, column_major int2x3 c)
{
    show(r + c);
    show(c % r);
    show(r & c);
    show(c | r);
    show(r ^ c);
    show(r << c);
    show(c >> r);
    r |= c;
    show(r);
    c <<= r;
    show(c);
}
void answers(row_major bool2x3 r, column_major bool2x3 c)
{
    show(r && c);
    show(c || r);
    show(r == c);
}
void places(row_major float2x3 r, column_major float2x3 c, int i)
{
    show(i > 0 ? r : c);
    show(i > 0 ? c : r);
    show(in_columns(c) + r);
    add_one(r);
    show(r);
    Holder h = { c, r };
    show(h.rows - h.columns);
    h.rows += h.columns;
    show(h.rows);
    row_major float2x3 first[2] = { r, c };
    column_major float2x3 second[2] = { c, r };
    first[i] += second[i];
    second[i - 1] = first[i];
    show(first[1]);
    show(second[0]);
    for (int k = 0; k < 3; ++k)
    {
        r = r + c;
        c = c * 0.5 + r;
    }
    show(r);
    show(c);
}
void main()
{
    numbers(float2x3(1, 2, 3, 4, 5, 6), float2x3(8, 4, 3, 2, 16, 1));
    integers(int2x3(1, 2, 3, 4, 5, 6), int2x3(8, 4, 3, 2, 1, 7));
    answers(bool2x3(true, false, true, false, true, false), bool2x3(true, true, false, false, true, true));
    places(float2x3(1, 2, 3, 4, 5, 6), float2x3(8, 4, 3, 2, 16, 1), 1);
}
