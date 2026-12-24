// targets: spirv
void stop(NativeString text) { abort(text); }

[shader("compute")] [numthreads(1, 1, 1)]
void stops(uint3 id : SV_DispatchThreadID)
{
    if (id.x > 8) stop(id.x > 16 ? "too far" : "far");
}
