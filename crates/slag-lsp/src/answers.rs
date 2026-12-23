//! Writes what the compiler has found out the way the protocol wants it.

use crate::document::{Document, utf16_len};
use crate::files::Files;
use crate::json::{Json, object};
use crate::library;
use crate::settings::Commit;
use slag::editor::{
    About, Color, Colored, Hint, Shape, Signatures, Spot, Suggestion, Suggestions, Symbol,
};

/// Everything about a name, as the text of a box beside it.
///
/// `line` gives the number of the line of a place, counted from 0.
pub fn hover(about: &About, files: &Files, line: impl Fn(&Spot) -> usize) -> String {
    let more = details(about, files, line);
    format!("```\n{}\n```\n{more}", about.code)
}

/// What [`hover`] says below the code.
pub fn details(about: &About, files: &Files, line: impl Fn(&Spot) -> usize) -> String {
    let mut out = String::new();
    // Upstream leaves room for the text about a declaration also when there is none.
    if about.is_declaration {
        out += &format!("\n{}\n", about.docs);
    } else if about.code.starts_with("#define ") {
        out += "\n";
    }
    let known = about.library.as_deref().and_then(library::text);
    if let Some(text) = known {
        out += &format!("\n{}\n", slag::editor::markdown(text));
    }
    if !about.remark.is_empty() {
        out += &format!("\n{}\n\n", about.remark);
    }
    if let Some(spot) = &about.declared {
        let path = files.short(&spot.path);
        out += &format!("Defined in {path}({})\n", line(spot) + 1);
    }
    let is_named = |p: &str| p.starts_with(|c: char| c.is_alphabetic() || c == '_');
    if about.library.as_deref().is_some_and(is_named) {
        out += "Defined in the core library\n";
    }
    if about.others > 0 {
        let s = if about.others > 1 { "s" } else { "" };
        out += &format!("\n +{} overload{s}", about.others);
    }
    out
}

pub fn markdown(text: String) -> Json {
    object! { "kind": "markdown", "value": text }
}

pub fn location(files: &Files, spot: &Spot, document: &Document) -> Json {
    object! {
        "uri": files.uri(&spot.path),
        "range": document.range(spot.start, spot.end),
    }
}

/// The number of a picture for something in a list.
fn item_kind(shape: Shape) -> usize {
    match shape {
        Shape::Namespace => 9,
        Shape::Struct => 22,
        Shape::Class | Shape::Alias | Shape::AssociatedType | Shape::Extension => 7,
        Shape::Interface => 8,
        Shape::Enum => 13,
        Shape::EnumCase => 20,
        Shape::Function => 3,
        Shape::Method | Shape::Subscript => 2,
        Shape::Constructor => 4,
        Shape::Property => 10,
        Shape::Field | Shape::Variable => 6,
        Shape::Constant => 21,
        Shape::TypeParameter => 25,
        Shape::Keyword | Shape::Macro => 14,
        Shape::File => 17,
        Shape::Folder => 19,
    }
}

/// The number of a picture for a declaration in the outline of a file.
fn symbol_kind(shape: Shape) -> usize {
    match shape {
        Shape::Namespace => 3,
        Shape::Struct => 23,
        Shape::Class | Shape::Alias | Shape::Extension => 5,
        Shape::Interface => 11,
        Shape::Enum => 10,
        Shape::EnumCase => 22,
        Shape::Function => 12,
        Shape::Method => 6,
        Shape::Constructor => 9,
        Shape::Subscript => 25,
        Shape::Property => 7,
        Shape::Field => 8,
        Shape::Constant => 14,
        Shape::AssociatedType | Shape::TypeParameter => 26,
        Shape::Variable | Shape::Keyword | Shape::Macro => 13,
        Shape::File | Shape::Folder => 1,
    }
}

/// Characters that nobody writes in a name, so that writing one can also accept the name.
const COMMITS: &str = ",.;:()[]<>{}*&^%!-=+|/?";

/// The names that could stand at the cursor. Each knows its number, with which the editor asks for more.
pub fn items(found: &Suggestions, serial: usize, commit: Commit) -> Json {
    let commits = match commit {
        Commit::Never => false,
        Commit::Members => found.is_member,
        Commit::Always => true,
    };
    let all: Vec<Json> = COMMITS.chars().map(|c| c.to_string().into()).collect();
    let one = |(i, s): (usize, &Suggestion)| {
        let mut out = object! { "label": s.label.as_str(), "kind": item_kind(s.shape) };
        if !s.detail.is_empty() {
            out = out.with("detail", s.detail.as_str());
        }
        if let Some(rank) = s.rank {
            out = out.with("sortText", format!("{rank}:{}", s.label));
        }
        if commits {
            out = out.with("commitCharacters", all.clone());
        }
        out.with("data", format!("{serial}:{i}"))
    };
    Json::List(found.list.iter().enumerate().map(one).collect())
}

pub fn file_item(name: &str, detail: &str, is_folder: bool, range: Json, text: String) -> Json {
    let shape = if is_folder {
        Shape::Folder
    } else {
        Shape::File
    };
    object! {
        "label": name,
        "kind": item_kind(shape),
        "detail": detail,
        "textEdit": object! { "range": range, "newText": text },
    }
}

pub fn signatures(found: &Signatures, files: &Files, line: impl Fn(&Spot) -> usize + Copy) -> Json {
    let list = found.list.iter().map(|s| {
        let label = s.about.code.as_str();
        // An editor counts the characters of the label as it counts those of a file.
        let place = |at: u32| Json::from(utf16_len(&label[..at as usize]));
        let params = s.params.iter().map(|&(a, b)| {
            object! { "label": vec![place(a), place(b)] }
        });
        object! {
            "label": label,
            "documentation": markdown(details(&s.about, files, line)),
            "parameters": params.collect::<Vec<_>>(),
        }
    });
    object! {
        "signatures": list.collect::<Vec<_>>(),
        "activeSignature": found.best,
        "activeParameter": found.argument,
    }
}

pub fn hint(h: &Hint, document: &Document) -> Json {
    let place = document.position(h.at as usize);
    let out = object! {
        "position": place.clone(),
        "label": h.text.as_str(),
        "kind": if h.is_type { 1 } else { 2 },
    };
    if !h.is_type {
        return out.with("paddingRight", true);
    }
    // Whoever wants the type in the file gets it with a click.
    let range = object! { "start": place.clone(), "end": place };
    let edit = object! { "range": range, "newText": format!(" {}", h.text) };
    out.with("textEdits", vec![edit])
}

/// The names of the colors, in the order of their numbers.
pub const COLORS: [&str; 9] = [
    "type",
    "enumMember",
    "variable",
    "parameter",
    "function",
    "property",
    "namespace",
    "keyword",
    "macro",
];

fn color(c: Color) -> usize {
    match c {
        Color::Type => 0,
        Color::EnumCase => 1,
        Color::Variable => 2,
        Color::Parameter => 3,
        Color::Function => 4,
        Color::Property => 5,
        Color::Namespace => 6,
        Color::Keyword => 7,
        Color::Macro => 8,
    }
}

/// The colored words. Each says how far it is from the one before.
pub fn colors(all: &[Colored], document: &Document) -> Json {
    let mut data: Vec<Json> = Vec::new();
    let (mut line, mut start, mut end) = (0, 0, 0);
    for c in all {
        let (from, to) = (c.start as usize, c.end as usize);
        if from < end {
            continue;
        }
        let here = document.line_of(from);
        let since = if here == line {
            start
        } else {
            document.start_of(here)
        };
        let far = utf16_len(&document.text[since..from]);
        let len = utf16_len(&document.text[from..to]);
        data.extend([here - line, far, len, color(c.color), 0].map(Json::from));
        (line, start, end) = (here, from, to);
    }
    object! { "data": data }
}

/// The declarations of a file, those inside of others below them.
pub fn symbols(all: &[Symbol], document: &Document) -> Json {
    let one = |s: &Symbol| {
        let (start, end) = (s.start.min(s.name_start), s.end.max(s.name_end));
        object! {
            "name": s.name.as_str(),
            "kind": symbol_kind(s.shape),
            "range": document.range(start, end),
            "selectionRange": document.range(s.name_start, s.name_end),
            "children": symbols(&s.inside, document),
        }
    };
    Json::List(all.iter().map(one).collect())
}

/// The same for an editor that knows no tree.
pub fn flat_symbols(all: &[Symbol], document: &Document, uri: &str) -> Json {
    let mut out = Vec::new();
    let mut open: Vec<(&Symbol, &str)> = all.iter().rev().map(|s| (s, "")).collect();
    while let Some((s, around)) = open.pop() {
        let place = object! { "uri": uri, "range": document.range(s.start, s.end) };
        out.push(object! {
            "name": s.name.as_str(),
            "kind": symbol_kind(s.shape),
            "location": place,
            "containerName": around,
        });
        open.extend(s.inside.iter().rev().map(|i| (i, s.name.as_str())));
    }
    Json::List(out)
}

pub fn text_edit(document: &Document, start: u32, end: u32, text: &str) -> Json {
    object! { "range": document.range(start, end), "newText": text }
}
