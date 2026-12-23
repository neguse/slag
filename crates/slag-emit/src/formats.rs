//! The formats of images that shaders write to.

use slag_base::{Diag, Span, text};
use slag_ir::{Format, GlobalId, Lang, Module, Target, Texture};

/// The type of the texture that a global binds, with the format that its declaration names.
pub fn named_format(m: &Module<Target>, g: GlobalId, t: Texture) -> Texture {
    match m.globals[g].format {
        Format::UNKNOWN => t,
        format => Texture { format, ..t },
    }
}

/// Says that a target has no word for the format of an image, and what happens without it.
pub fn unusual_format(lang: Lang, format: Format, at: Span) -> Diag {
    let backend = match lang {
        Lang::Spirv => "SPIRV",
        Lang::Glsl => "GLSL",
        _ => "WGSL",
    };
    let name = format.name();
    let d = Diag::warning(
        31105,
        at,
        text!("Image format '{name}' is not explicitly supported by the {backend} backend"),
    );
    if lang == Lang::Wgsl {
        return d
            .here("not every device has this format for images that a shader writes")
            .help("ask the device for the feature 'texture-formats-tier1', or use a format such as 'rgba8', 'rgba16f' or 'r32f'");
    }
    d.here("this image is declared without a format")
        .help("make sure that the device can use images without a format")
}
