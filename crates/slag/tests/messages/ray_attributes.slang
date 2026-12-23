// Vulkan has one variable for the attributes of all hits that a shader reports.

struct Sphere { float3 normal; };
struct Box { float2 at; };

void box(float t) { ReportHit(t, 1, Box(t)); }

[shader("intersection")]
void both()
{
    ReportHit(1, 0, Sphere(1));
    if (RayTCurrent() > 2) ReportHit(2, 0, Sphere(2));
    box(3);
}
[shader("intersection")] void one() { box(1); ReportHit(2, 1, Box(2)); }
