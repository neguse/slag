struct Vertex
{
    @builtin(position) place: vec4f,
    @location(0) uv: vec2f,
}

@group(0) @binding(0) var picture: texture_2d<f32>;

@vertex
fn move(@builtin(vertex_index) i: u32) -> Vertex
{
    var v: Vertex;
    return v;
}
