// The order of rows and columns in memory is about matrices only.

row_major float4x4 fine;
row_major float4x4 also[2];
column_major float single;
row_major float3 row;

struct Holder<T> { row_major T inside; }

row_major float3 give(column_major float x) {
    row_major float y = x;
    row_major float4x4 z = float4x4(0);
    return y + z[0].xyz;
}

StructuredBuffer<row_major float> buffer;
row_major struct Rows { float4x4 a; }
