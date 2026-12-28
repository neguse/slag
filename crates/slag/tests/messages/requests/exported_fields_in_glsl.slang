// These words mean something in the language even where they name a field.

struct Line { float length; float3 at; }
struct Ray { float3 sample; Line line; }

export float across(Ray ray) { return ray.line.length + ray.sample.x; }
