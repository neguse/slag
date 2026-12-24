/// One file of the library.
#[derive(Clone, Copy, Debug)]
pub struct File {
    pub name: &'static str,
    pub text: &'static str,
}

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        &[$(File {
            name: $name,
            text: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/slang/", $name)),
        }),*]
    };
}

/// The files that make up the module `core`. Each is read on its own, so macros of one do not reach another.
pub const CORE: &[File] = files![
    "core.slang",
    "diff.slang",
    "types.slang",
    "small.slang",
    "math.slang",
    "buffer.slang", "address.slang",
    "size.slang",
    "texture.slang", "descriptor.slang", "feedback.slang", "ray.slang", "hit_object.slang",
    "coop_vec.slang", "coop_product.slang", "coop_mat.slang", "tensor.slang",
    "wave.slang", "wave_sets.slang", "stage.slang", "pieces.slang", "semantic.slang", "cuda.slang",
];

/// The modules that a program has to import, each with its files.
pub const MODULES: &[(&str, &[File])] = &[
    (
        "experimental/workgraph",
        files!["experimental/workgraph.slang"],
    ),
    (
        "glsl",
        files![
            "glsl/types.slang", "glsl/values.slang", "glsl/math.slang",
            "glsl/texture.slang", "glsl/image.slang", "glsl/atomic.slang",
            "glsl/threads.slang", "glsl/rays.slang",
        ],
    ),
    (
        "slang/collections",
        files!["collections/keys.slang", "collections/containers.slang"],
    ),
    ("slang/functional", files!["functional.slang"]),
    (
        "slang/neural",
        files![
            "neural/vectors.slang", "neural/addresses.slang", "neural/shared.slang",
            "neural/products.slang", "neural/layers.slang", "neural/encoder.slang",
            "neural/converter.slang",
        ],
    ),
    ("slang/numerics", files!["numerics/functions.slang"]),
    (
        "slang/numerics/__types",
        files!["numerics/interfaces.slang", "numerics/types.slang"],
    ),
    (
        "slang/numerics/differentiable",
        files!["numerics/differentiable.slang"],
    ),
    (
        "slang/numerics/differentiable/__types",
        files!["numerics/differentiable_types.slang"],
    ),
    (
        "slang/raytracing/portable",
        files!["raytracing/types.slang", "raytracing/inputs.slang", "raytracing/programs.slang"],
    ),
];
