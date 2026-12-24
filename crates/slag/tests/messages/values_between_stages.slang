// Types that no stage can receive from the one before, or give to the next.
struct Wide { float4 place : SV_Position; Atomic<int> count : COUNT; }
struct Rate { float4 place : SV_Position; DifferentialPair<float> rate : RATE; }
struct Fine { float4 place : SV_Position; bool2 flags : FLAGS; int2x2 grid : GRID; }
struct Point { float4 place : SV_Position; }

[shader("vertex")]
Atomic<int> a() : COUNT { return {}; }

[shader("vertex")]
Wide b() { return {}; }

[shader("fragment")]
float4 c(Rate rate) : SV_Target { return 0; }

[shader("fragment")]
float4 d(CoopVec<float, 4> v : COLOR, matrix<float, 5, 2> grid : GRID) : SV_Target { return 0; }

[shader("vertex")]
void e(inout TriangleStream<Point> points) { }

[shader("vertex")]
Fine f() { return {}; }

[shader("fragment")]
float4 g(Fine fine) : SV_Target { return fine.flags.x ? 1 : fine.grid[0][0]; }

[shader("mesh")] [numthreads(1, 1, 1)] [outputtopology("triangle")]
void h(out vertices Point points[3], out indices float3 corners[1]) { SetMeshOutputCounts(3, 1); }
