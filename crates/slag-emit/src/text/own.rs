//! The names that stay as they are in the source, because code outside of the output looks for them.
//!
//! Every language lets a program give the name of a function of its library to something else, and then each use of the name means the new thing.
//! So where a program gives others a function `saturate`, a text that needs the one of the library would quietly call this one.
//! Only the finished text shows whether it needs it. Until then a mark stands in front of each such name, and without it the word belongs to the language.

use super::Emitter;
use slag_base::{Diag, Map, Set, Span, Text, text};
use slag_ir::Lang;

/// No name of a source contains it, because `scrub` and `is_usable` let only letters, digits and underscores through.
const MARK: char = '\u{3}';
/// The same for the name of a field. It can be a word of the language as well, because nothing but its struct has it.
const FIELD: char = '\u{4}';

/// What others look for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    EntryPoint,
    Function,
    /// A struct in the signature of a function.
    Struct,
    /// A field of such a struct.
    Field,
    Param,
}

/// Something that stays as it is in the source.
pub struct Own {
    pub kind: Kind,
    pub at: Span,
    pub name: Text,
}

/// Something that others find only by a name that it does not have in the source.
pub struct Renamed {
    pub kind: Kind,
    pub at: Span,
    pub own: Text,
    pub new: Text,
}

impl Renamed {
    pub fn warning(&self, lang: Lang) -> Diag {
        let Renamed { own, new, .. } = self;
        let what = match self.kind {
            Kind::EntryPoint => text!("the entry point '{own}'"),
            Kind::Function => text!("the exported function '{own}'"),
            Kind::Struct => text!("the struct '{own}' of an exported function"),
            Kind::Field => text!("the field '{own}' in a struct of an exported function"),
            Kind::Param => text!("the parameter '{own}'"),
        };
        let what = text!(
            "{what} cannot keep its name in {}, and is called '{new}'",
            lang.title()
        );
        let user = match self.kind {
            Kind::EntryPoint => "give the pipeline",
            Kind::Param => "look for",
            _ => "write",
        };
        let place = match self.kind {
            Kind::EntryPoint | Kind::Param => "",
            _ => " in the code that is linked with it",
        };
        Diag::warning(40100, self.at, what)
            .help(text!("choose another name, or {user} '{new}'{place}"))
    }
}

/// How the name of a field that stays as it is stands in the text until its end.
pub fn field(name: &str) -> Text {
    text!("{FIELD}{name}")
}

/// A name without its mark, if it has one.
pub fn bare(name: &str) -> &str {
    name.trim_start_matches([MARK, FIELD])
}

/// Whether something of Metal's library could have such a name. All of these are visible as if they were global.
fn is_like_metal(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
}

/// What a call of a function writes, which has to mean the one of the program.
pub fn called(lang: Lang, name: &str) -> Text {
    let is_beside = name.strip_prefix(MARK).is_some_and(is_like_metal);
    match lang == Lang::Metal && is_beside {
        true => text!("::{name}"),
        false => name.into(),
    }
}

impl Emitter<'_> {
    /// How the name of anything else that stays as it is stands in the text until its end.
    pub fn keep(&mut self, kind: Kind, at: Span, name: &str) -> Text {
        self.own.push(Own {
            kind,
            at,
            name: name.into(),
        });
        text!("{MARK}{name}")
    }
    /// Another name for something that was to stay as it is, with a warning.
    pub fn rename(&mut self, kind: Kind, at: Span, name: &str) -> Text {
        let renamed = Renamed {
            kind,
            at,
            own: name.into(),
            new: self.namer.fresh(name),
        };
        self.renamed.push(renamed.warning(self.lang));
        renamed.new
    }
    /// Takes the marks out of the finished text, and gives other names to what the text would mix up with something of the language.
    pub fn settle_names(&mut self, text: Text) -> Text {
        let own: Set<Text> = self.own.iter().map(|o| o.name.clone()).collect();
        let used = used_words(&text, self.lang, |w| own.contains(w));
        let mut new: Map<Text, Text> = Map::new();
        for o in self.own.iter().filter(|o| used.contains(&o.name)) {
            let name = new.get_or_insert_with(o.name.clone(), || self.namer.fresh(&o.name));
            let renamed = Renamed {
                kind: o.kind,
                at: o.at,
                own: o.name.clone(),
                new: name.clone(),
            };
            self.renamed.push(renamed.warning(self.lang));
        }
        let is_beside =
            |o: &&Own| self.lang == Lang::Metal && o.kind == Kind::Struct && is_like_metal(&o.name);
        let global: Set<&str> = self
            .own
            .iter()
            .filter(is_beside)
            .map(|o| &*o.name)
            .collect();
        let mut out = Text::new();
        let text: Text = text.chars().filter(|&c| c != FIELD).collect();
        for (k, part) in text.split(MARK).enumerate() {
            let end = part.find(|c| !is_part(c)).unwrap_or(part.len());
            let (name, rest) = part.split_at(end);
            if k > 0 {
                let other = new.get(name);
                if other.is_some() && out.ends_with("::") {
                    // Metal's library has nothing with the new name.
                    out.truncate(out.len() - 2);
                }
                if global.contains(name) && other.is_none() && !out.ends_with("struct ") {
                    out.push_str("::");
                }
                out.push_str(other.map_or(name, |n| n));
                out.push_str(rest);
            } else {
                out.push_str(part);
            }
        }
        out
    }
}

fn is_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The words of a text that have no mark, as far as somebody asks for them, and that a declaration of the program could hide.
///
/// What follows a dot or two colons belongs to something else, and attributes have words of their own.
fn used_words(text: &str, lang: Lang, is_wanted: impl Fn(&str) -> bool) -> Set<Text> {
    let mut out = Set::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let before = &text[..text.len() - rest.len()];
        if is_part(c) {
            let end = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
            let (word, after) = rest.split_at(end);
            let is_attribute = before.ends_with('@');
            let is_member = [".", "->", "::"].iter().any(|s| before.ends_with(s));
            // What a parameter is for has a place of its own. It can stand beside a function with the same name.
            let is_role = lang == Lang::Hlsl
                && (before.ends_with(": ") && !after.starts_with('(')
                    || matches!(word, "indices" | "payload" | "primitives" | "vertices"));
            let is_own = before.ends_with([MARK, FIELD]);
            if !(is_own || is_member || is_attribute || is_role) && is_wanted(word) {
                out.insert(word.into());
            }
            let has_words = is_attribute
                || lang == Lang::Glsl && word == "layout"
                || lang == Lang::Hlsl && before.ends_with(": ") && is_place(word);
            rest = match has_words && after.starts_with('(') {
                true => behind(after, "(", ")"),
                false => after,
            };
            continue;
        }
        let next = &rest[c.len_utf8()..];
        let starts_line = || before.trim_end_matches(' ').ends_with('\n');
        rest = match c {
            '"' => behind_quotes(next),
            // A line for the preprocessor.
            '#' => next.find('\n').map_or("", |at| &next[at..]),
            '[' if lang == Lang::Metal && next.starts_with('[') => behind(rest, "[[", "]]"),
            '[' if lang == Lang::Hlsl && starts_line() => behind(rest, "[", "]"),
            _ => next,
        };
    }
    out
}

/// Whether a word of HLSL says behind a declaration where that lies, or which stages have access to it.
fn is_place(word: &str) -> bool {
    matches!(word, "packoffset" | "read" | "register" | "write")
}

/// What follows the end of something that starts here and may contain more of its kind.
fn behind<'a>(text: &'a str, open: &str, close: &str) -> &'a str {
    let mut rest = text;
    let mut depth = 0u32;
    while let Some(c) = rest.chars().next() {
        if let Some(r) = rest.strip_prefix(open) {
            (depth, rest) = (depth + 1, r);
        } else if let Some(r) = rest.strip_prefix(close) {
            (depth, rest) = (depth.saturating_sub(1), r);
            if depth == 0 {
                break;
            }
        } else {
            let next = &rest[c.len_utf8()..];
            rest = if c == '"' { behind_quotes(next) } else { next };
        }
    }
    rest
}

/// What follows a text in quotes, whose first quote has gone.
fn behind_quotes(text: &str) -> &str {
    let mut is_escaped = false;
    let end = text.find(|c| {
        let is_end = c == '"' && !is_escaped || c == '\n';
        is_escaped = c == '\\' && !is_escaped;
        is_end
    });
    end.map_or("", |at| &text[at + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use slag_base::List;

    fn words(text: &str, lang: Lang) -> List<Text> {
        let known = ["mix", "color", "set", "branch", "buffer", "position"];
        let found = used_words(text, lang, |w| known.contains(&w));
        found.iter().cloned().collect()
    }

    #[test]
    fn a_word_of_the_language_is_no_name_of_the_program() {
        assert_eq!(&*words("return mix(a_0, b_0);", Lang::Glsl)[0], "mix");
        assert_eq!(words("return \u{3}mix(a_0) + mix_0;", Lang::Glsl).len(), 0);
        let text = "s_0.color = p_0->set; printf(\"mix\");";
        assert_eq!(words(text, Lang::Metal).len(), 0);
        assert_eq!(&*words("a_0 > mix(b_0)", Lang::Metal)[0], "mix");
        assert_eq!(words("access::set, color::x", Lang::Metal).len(), 1);
    }

    #[test]
    fn attributes_have_words_of_their_own() {
        assert_eq!(words("float4 a_0 [[color(0)]];", Lang::Metal).len(), 0);
        assert_eq!(words("\n    [branch]\n    if (a)", Lang::Hlsl).len(), 0);
        assert_eq!(words("a_0 = b_0[mix(c_0)];", Lang::Hlsl).len(), 1);
        assert_eq!(words("float4 a_0 : color, float b_0", Lang::Hlsl).len(), 0);
        assert_eq!(words("c_0 ? a_0 : mix(b_0)", Lang::Hlsl).len(), 1);
        let text = "float a_0 : read(set, mix) : write(color);";
        assert_eq!(words(text, Lang::Hlsl).len(), 0);
        let text = "Texture2D a_0 : register(set, mix);";
        assert_eq!(words(text, Lang::Hlsl).len(), 0);
        assert_eq!(
            words("@builtin(position) a_0 : vec4<f32>", Lang::Wgsl).len(),
            0
        );
        assert_eq!(
            words("layout(set = 0, binding = 1) uniform", Lang::Glsl).len(),
            0
        );
        assert_eq!(words("layout(std430) buffer A_0", Lang::Glsl).len(), 1);
    }
}
