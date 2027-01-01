//! What the source says about its declarations and code does not need: places chosen by hand, attributes, defaults.
//!
//! Layout decides bindings and offsets from the places, and reflection repeats the rest to the host.
//! A module without notes is complete. Passes copy them or drop them, but never read them.

use crate::types::{ConstId, TypeId};
use slag_base::{List, Name, Span, bytes_in, id};

id!(NoteId);

#[derive(Clone, Debug, Default)]
pub struct Note {
    /// The name that the host sees, where it is not the name of the item.
    /// It is empty for a member without a name, and `$base` for the part that a struct inherits.
    pub name: Option<Name>,
    pub origin: Origin,
    pub places: List<Place>,
    pub attrs: List<Attr>,
    /// The value that the source gives to a parameter or a member.
    pub default: Option<ConstId>,
    /// Declared `shared`.
    pub shared: bool,
    /// Data at global scope without the word `uniform`. The author may have meant a `static` variable.
    pub implicit: bool,
    /// The types that can be inside of a value of an interface, on the struct that stands for the interface.
    pub choices: Option<List<Choice>>,
    /// The declaration, for messages about items that have no span of their own.
    pub span: Span,
}

/// What a type was in the source, where expansion replaced it with one that looks different to the host.
///
/// It describes the type that remains when arrays, pointers and buffers around it are taken away.
/// A member `float1 a[4]` is an array of four `float` whose origin is [`Origin::Vector1`].
/// The containers of the stages are the exception, because they are always outermost.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Origin {
    #[default]
    Same,
    /// A vector of one component, which is a scalar here.
    Vector1,
    /// An enumeration, which is its integer here.
    Enum(Name),
    /// `TextureBuffer<T>`, which is a constant buffer here but uses the numbers of textures.
    TextureBuffer,
    /// A `buffer` block of GLSL, which is a structured buffer here.
    StorageBlock,
    /// `atomic_uint` of GLSL, which is a number in a structured buffer here.
    Counter,
    /// `InputPatch<T, N>` and `OutputPatch<T, N>`, which are arrays here.
    InputPatch,
    OutputPatch,
    /// `PointStream<T>` and its relatives. The type here is that of one vertex.
    Stream,
    /// `OutputVertices<T, N>` and `OutputPrimitives<T, N>`, which are arrays here.
    Vertices,
    /// `OutputIndices<T, N>`, which is an array here.
    Indices,
    /// `DescriptorHandle<T>`, which is a number or two here.
    Handle,
    /// `Optional<T>`, which is a struct here. This is in the note of the struct, and not of what has the type.
    Optional,
    /// `void`, which is a struct without fields here. A generic type can have members of it.
    Void,
    /// A function, which is a struct without fields here, because everybody knows which one it is without the value.
    /// In memory there is room for its address all the same. This is in the note of the struct.
    Function,
    /// The type of `nullptr`, for which the same holds.
    Null,
}

/// A type that can be inside of a value of an interface.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Choice {
    pub name: Name,
    /// What the header of the value has for this type.
    pub number: u32,
    pub ty: TypeId,
}

/// Where the source puts a parameter or a member.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: At,
    pub span: Span,
    /// The word in the span that says what kind of place this is: `register` or `binding`.
    pub word: Span,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum At {
    /// `register(t3, space1)`. Layout reads the words, because their meaning depends on the target. `space` may be missing.
    Register { word: Name, space: Name },
    /// `[[vk::binding(index, set)]]` or `layout(binding = index, set = set)`.
    Binding { index: u32, set: u32 },
    /// `[[vk::input_attachment_index(n)]]`
    InputAttachment(u32),
    /// `[[vk::location(n)]]`
    Location(u32),
    /// `[[vk::index(n)]]`, the second number of a location that two outputs share.
    Index(u32),
    /// `packoffset(c1.y)`, in bytes.
    Offset(u32),
    /// `[[vk::offset(n)]]`, in bytes. The fields after it follow it.
    Byte(u32),
    /// `[[vk::push_constant]]`
    PushConstant,
    /// `[[vk::shader_record]]`
    ShaderRecord,
    /// `[allow("overlapping-bindings")]`. Two parameters that both have it can be at the same place.
    Shared,
}

/// An attribute that the user declared.
#[derive(Clone, PartialEq, Debug)]
pub struct Attr {
    pub name: Name,
    pub args: List<AttrArg>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AttrArg {
    Int(i64),
    Float(f64),
    String(Name),
    /// A type or another argument that has no value to report.
    Other,
}

impl Origin {
    /// The origins without a name of their own, as the text form writes them.
    pub const WORDS: [(&'static str, Origin); 14] = [
        ("vector1", Origin::Vector1),
        ("texture_buffer", Origin::TextureBuffer),
        ("storage_block", Origin::StorageBlock),
        ("counter", Origin::Counter),
        ("input_patch", Origin::InputPatch),
        ("output_patch", Origin::OutputPatch),
        ("stream", Origin::Stream),
        ("vertices", Origin::Vertices),
        ("indices", Origin::Indices),
        ("handle", Origin::Handle),
        ("optional", Origin::Optional),
        ("void", Origin::Void),
        ("function", Origin::Function),
        ("null", Origin::Null),
    ];
    pub fn word(self) -> &'static str {
        Origin::WORDS
            .iter()
            .find(|w| w.1 == self)
            .map_or("", |w| w.0)
    }
    /// Whether memory has room for an address where the value says nothing.
    pub fn is_silent_address(self) -> bool {
        matches!(self, Origin::Function | Origin::Null)
    }
    /// What counts in memory, where a handle is like any other number.
    pub fn in_memory(self) -> Origin {
        match self {
            Origin::Handle => Origin::Same,
            o => o,
        }
    }
}

impl Note {
    pub fn bytes(&self) -> usize {
        let Note {
            name: _,
            origin: _,
            places,
            attrs,
            default: _,
            shared: _,
            implicit: _,
            choices,
            span: _,
        } = self;
        let choices = choices.as_ref().map_or(0, List::bytes);
        let attrs = attrs.bytes() + bytes_in(attrs.iter().map(|a| &a.args));
        places.bytes() + attrs + choices
    }
    /// The first place of a kind.
    pub fn place<T>(&self, pick: impl Fn(At) -> Option<T>) -> Option<(T, Span)> {
        self.places
            .iter()
            .find_map(|p| pick(p.at).map(|x| (x, p.span)))
    }
    /// The word that says what the first place of a kind is.
    pub fn word_of(&self, is_it: impl Fn(At) -> bool) -> Span {
        let found = self.places.iter().find(|p| is_it(p.at));
        found.map_or(Span::NONE, |p| p.word)
    }
}
