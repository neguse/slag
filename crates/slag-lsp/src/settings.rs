//! What the user of an editor has chosen. The names are those of upstream's server, so that its extensions work with this one.

use crate::json::Json;

/// When a character also accepts the name that is selected in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Commit {
    Never,
    Members,
    Always,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    /// Each as `NAME` or `NAME=text`.
    pub macros: Vec<String>,
    pub search: Vec<String>,
    /// Looks for modules in all folders that are open in the editor.
    pub everywhere: bool,
    pub commit: Commit,
    pub formats: bool,
    pub format_program: String,
    pub format_style: String,
    /// The style where no file says one.
    pub format_fallback: String,
    /// Lets formatting while typing move text to another line.
    pub typing_moves_lines: bool,
    pub range_moves_lines: bool,
    pub shows_types: bool,
    pub shows_parameters: bool,
    /// The sources are those of an engine with blocks around them.
    pub is_vfx: bool,
    /// The language version for sources that do not name one.
    pub version: Option<u32>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            macros: Vec::new(),
            search: Vec::new(),
            everywhere: true,
            commit: Commit::Members,
            formats: true,
            format_program: String::new(),
            format_style: "file".into(),
            format_fallback: "{BasedOnStyle: Microsoft}".into(),
            typing_moves_lines: false,
            range_moves_lines: false,
            shows_types: false,
            shows_parameters: false,
            is_vfx: false,
            version: None,
        }
    }
}

/// The names of all settings, in the order in which the editor is asked for them.
pub const NAMES: [&str; 14] = [
    "slang.predefinedMacros",
    "slang.additionalSearchPaths",
    "slang.searchInAllWorkspaceDirectories",
    "slang.enableCommitCharactersInAutoCompletion",
    "slang.format.enableFormatOnType",
    "slang.format.clangFormatLocation",
    "slang.format.clangFormatStyle",
    "slang.format.clangFormatFallbackStyle",
    "slang.format.allowLineBreakChangesInOnTypeFormatting",
    "slang.format.allowLineBreakChangesInRangeFormatting",
    "slang.inlayHints.deducedTypes",
    "slang.inlayHints.parameterNames",
    "slang.workspaceFlavor",
    "slang.predefinedLanguageVersion",
];

impl Settings {
    /// Takes over the value of a setting. `null` means what holds without the setting.
    ///
    /// The error is for the user, whose old choice then stays.
    pub fn set(&mut self, name: &str, value: &Json) -> Result<(), String> {
        let normal = Settings::default();
        let is_on = |normal: bool| value.bool().unwrap_or(normal);
        let text = |normal: &str| value.text().unwrap_or(normal).to_string();
        let list = || {
            let items = value.list().iter().filter_map(Json::text);
            items.map(str::to_string).collect()
        };
        match name {
            "slang.predefinedMacros" => self.macros = list(),
            "slang.additionalSearchPaths" => self.search = list(),
            "slang.searchInAllWorkspaceDirectories" => self.everywhere = is_on(normal.everywhere),
            "slang.enableCommitCharactersInAutoCompletion" => {
                self.commit = match (value.text(), value.bool()) {
                    (Some("on"), _) | (_, Some(true)) => Commit::Always,
                    (Some("off"), _) | (_, Some(false)) => Commit::Never,
                    _ => Commit::Members,
                }
            }
            "slang.format.enableFormatOnType" => self.formats = is_on(normal.formats),
            "slang.format.clangFormatLocation" => self.format_program = text(""),
            "slang.format.clangFormatStyle" => self.format_style = text(&normal.format_style),
            "slang.format.clangFormatFallbackStyle" => {
                self.format_fallback = text(&normal.format_fallback)
            }
            "slang.format.allowLineBreakChangesInOnTypeFormatting" => {
                self.typing_moves_lines = is_on(false)
            }
            "slang.format.allowLineBreakChangesInRangeFormatting" => {
                self.range_moves_lines = is_on(false)
            }
            "slang.inlayHints.deducedTypes" => self.shows_types = is_on(false),
            "slang.inlayHints.parameterNames" => self.shows_parameters = is_on(false),
            "slang.workspaceFlavor" => {
                self.is_vfx = match value.text().unwrap_or_default() {
                    "" | "standard" => false,
                    "vfx" => true,
                    other => return Err(unknown(name, other, "'standard' or 'vfx'")),
                }
            }
            "slang.predefinedLanguageVersion" => {
                self.version = match value.text().unwrap_or_default() {
                    "" => None,
                    "default" | "legacy" | "2018" => Some(2018),
                    "2025" => Some(2025),
                    "2026" | "202b" | "latest" => Some(2026),
                    "2027" | "202c" => Some(2027),
                    other => return Err(unknown(name, other, "a version such as '2026'")),
                }
            }
            _ => {}
        }
        Ok(())
    }
    /// Whether the sources mean the same as with other settings.
    pub fn reads_like(&self, other: &Settings) -> bool {
        self.macros == other.macros
            && self.search == other.search
            && self.everywhere == other.everywhere
            && self.is_vfx == other.is_vfx
            && self.version == other.version
    }
    /// The macros that every source starts with.
    pub fn defines(&self) -> Vec<(String, String)> {
        let flavor = if self.is_vfx { VFX } else { &[] };
        let flavor = flavor.iter().map(|&(n, v)| (n.into(), v.into()));
        let own = self.macros.iter().map(|m| match m.split_once('=') {
            Some((name, text)) => (name.trim().to_string(), text.trim().to_string()),
            None => (m.trim().to_string(), String::new()),
        });
        flavor.chain(own.filter(|m| !m.0.is_empty())).collect()
    }
}

fn unknown(name: &str, value: &str, wanted: &str) -> String {
    format!("{name}: '{value}' is unknown, so the setting stays as it was. Write {wanted}.")
}

/// What the blocks around the sources of the engine mean for a compiler that does not know them.
const VFX: &[(&str, &str)] = &[
    ("VS", "__file_decl"),
    ("CS", "__file_decl"),
    ("GS", "__file_decl"),
    ("PS", "__file_decl"),
    ("RTX", "__file_decl"),
    ("PS_RTX", "__file_decl"),
    ("VS_RTX", "__file_decl"),
    ("MS", "__file_decl"),
    ("VS_MS_RTX", "__file_decl"),
    ("FRAGMENT_ANNOTATION", ""),
    ("DynamicCombo", "//"),
    ("DynamicComboRule", "//"),
    ("HEADER", "__ignored_block"),
    ("MODES", "__ignored_block"),
    ("PS_RENDER_STATE", "__ignored_block"),
    ("FEATURES", "__ignored_block"),
    ("COMMON", "__transparent_block"),
];

/// The settings in an object, whether their names are written as one word or as a path of objects.
pub fn written(settings: &Json) -> Vec<(&'static str, &Json)> {
    let find = |&name: &&'static str| {
        let path: Vec<&str> = name.split('.').collect();
        let nested = settings.at(&path);
        // An editor can leave out the first word that all of them share.
        let short = name.strip_prefix("slang.").and_then(|n| settings.get(n));
        let half = settings
            .get(path[0])
            .and_then(|s| s.get(&path[1..].join(".")));
        let value = settings.get(name).or(nested).or(half).or(short)?;
        Some((name, value))
    };
    NAMES.iter().filter_map(find).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_that_nobody_knows_changes_nothing() {
        let mut s = Settings::default();
        s.set("slang.workspaceFlavor", &"vfx".into()).unwrap();
        let said = s.set("slang.workspaceFlavor", &"x".into()).unwrap_err();
        assert!(said.contains("'standard' or 'vfx'"), "{said}");
        assert!(s.is_vfx);
        s.set("slang.workspaceFlavor", &Json::Null).unwrap();
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn names_can_be_one_word_or_a_path() {
        for text in [
            r#"{"slang.inlayHints.deducedTypes":true}"#,
            r#"{"slang":{"inlayHints":{"deducedTypes":true}}}"#,
            r#"{"slang":{"inlayHints.deducedTypes":true}}"#,
        ] {
            let settings = Json::parse(text).unwrap();
            let found = written(&settings);
            let name = "slang.inlayHints.deducedTypes";
            assert_eq!(found, [(name, &Json::Bool(true))], "{text}");
        }
    }

    #[test]
    fn macros_can_have_a_value() {
        let mut s = Settings::default();
        let list = vec![Json::from("A"), "B=2 = 3".into(), "".into()];
        s.set("slang.predefinedMacros", &list.into()).unwrap();
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(s.defines(), [pair("A", ""), pair("B", "2 = 3")]);
    }
}
