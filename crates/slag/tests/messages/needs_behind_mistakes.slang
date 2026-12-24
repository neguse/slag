// What a shader needs and the target lacks is reported together with the other mistakes of the program.

struct Payload { int a; }

int broken() { return missing; }

[shader("closesthit")]
void hit(inout Payload p, BuiltInTriangleIntersectionAttributes a) { discard; }

// This one says itself that it needs less, which is the only mistake about it.
[require(spvRayTracingKHR)]
[shader("closesthit")]
void declared(inout Payload p, BuiltInTriangleIntersectionAttributes a) { discard; }
