//! Talks to a language server the way an editor does, and writes down what it answers.
//!
//! The commands stand in the comments of a test file, and the text has the form that upstream's harness gives it, because the rules and the golden files check that text.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::json::Json;
use crate::work::Test;

/// Plays the session of a test file with a new server and returns the text to check.
///
/// Each test has a server of its own, so that no setting of one test reaches the next one.
pub fn play(
    server: &Path,
    file: &Path,
    source: &str,
    test: &Test,
    limit: Duration,
) -> Result<String, String> {
    let file = file
        .canonicalize()
        .map_err(|error| format!("{}: {error}", file.display()))?;
    // Windows puts a mark before such a path, which no editor shows.
    let file = match file.to_string_lossy().strip_prefix(r"\\?\") {
        Some(plain) => PathBuf::from(plain),
        None => file.clone(),
    };
    let mut player = Player {
        client: Client::start(server, limit)?,
        uri: uri_of(&file),
        folder: file.parent().unwrap_or(Path::new("/")).to_path_buf(),
        replies: config_replies(source)?,
        items: Vec::new(),
        saved: None,
        text: String::new(),
    };
    player.open(source, test)?;
    for line in source.lines() {
        if let Some(command) = line.trim_start().strip_prefix("//") {
            player.command(command.trim(), source)?;
        }
    }
    player.client.finish()?;
    Ok(redact(&player.text))
}

struct Player {
    client: Client,
    uri: String,
    folder: PathBuf,
    /// What the client answers when the server asks for a setting.
    replies: BTreeMap<String, Json>,
    items: Vec<Json>,
    saved: Option<Json>,
    text: String,
}

fn text(value: impl Into<String>) -> Json {
    Json::Text(value.into())
}

fn number(value: usize) -> Json {
    Json::Number(value as f64)
}

fn object<const N: usize>(members: [(&str, Json); N]) -> Json {
    Json::Object(
        members
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

/// Returns the member of a member, or nothing where one of them is missing.
fn at<'a>(value: &'a Json, path: &[&str]) -> Option<&'a Json> {
    path.iter().try_fold(value, |value, key| value.get(key))
}

fn text_at<'a>(value: &'a Json, path: &[&str]) -> &'a str {
    at(value, path).and_then(Json::text).unwrap_or_default()
}

fn number_at(value: &Json, path: &[&str]) -> usize {
    at(value, path).and_then(Json::number).unwrap_or_default()
}

/// Writes the end of a range as `line,character`.
fn place(value: &Json, path: &[&str]) -> String {
    let place = at(value, path).unwrap_or(&Json::Null);
    let (line, character) = (
        number_at(place, &["line"]),
        number_at(place, &["character"]),
    );
    format!("{line},{character}")
}

impl Player {
    /// Starts the session and opens the file with the settings that the test line asks for.
    fn open(&mut self, source: &str, test: &Test) -> Result<(), String> {
        let has = |name: &str| test.directive.option(name).is_some();
        let folder = |path: &str| {
            let path = self.folder.join(path);
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            object([("uri", text(uri_of(&path))), ("name", text(name))])
        };
        let own = self.folder.clone();
        let mut params = vec![
            ("processId".to_string(), Json::Null),
            ("capabilities".to_string(), object([])),
        ];
        let folders = if has("workspace-search-path-order") {
            vec![folder("first-root"), folder("second-root")]
        } else if has("additional-search-path-order") || has("workspace-search-toggle") {
            vec![folder("workspace-root")]
        } else if has("root-uri-only") {
            params.push(("rootUri".into(), text(uri_of(&own))));
            Vec::new()
        } else if has("root-path-only") {
            params.push(("rootPath".into(), text(own.to_string_lossy())));
            Vec::new()
        } else if has("multi-root") {
            vec![folder("."), folder("__empty_workspace_root__")]
        } else {
            vec![folder(".")]
        };
        params.push(("workspaceFolders".into(), Json::List(folders)));
        self.client
            .request("initialize", Json::Object(params), &self.replies)?;
        if has("config-pull") {
            self.client.notify("initialized", object([]))?;
            self.client.wait_for_settings(&self.replies)?;
        }
        if has("additional-search-path-order") {
            let path = text(own.join("additional-root").to_string_lossy());
            self.configure("slang.additionalSearchPaths", Json::List(vec![path]))?;
        }
        let document = object([
            ("uri", text(self.uri.clone())),
            ("languageId", text("slang")),
            ("version", number(0)),
            ("text", text(source)),
        ]);
        let params = object([("textDocument", document)]);
        self.client.notify("textDocument/didOpen", params)
    }

    fn configure(&mut self, key: &str, value: Json) -> Result<(), String> {
        let params = object([("settings", object([(key, value)]))]);
        self.client
            .notify("workspace/didChangeConfiguration", params)
    }

    /// Asks something about a place that the test gives as `line,column`, counted from 1.
    fn ask(&mut self, method: &str, place: &str) -> Result<Json, String> {
        let numbers = place
            .split([',', ' '])
            .map(|part| part.trim().parse::<usize>());
        let mut numbers = numbers.map_while(Result::ok);
        let (Some(line), Some(column)) = (numbers.next(), numbers.next()) else {
            return Err(format!("`{place}` is no place"));
        };
        let position = object([
            ("line", number(line.saturating_sub(1))),
            ("character", number(column.saturating_sub(1))),
        ]);
        let params = object([
            ("textDocument", object([("uri", text(self.uri.clone()))])),
            ("position", position),
            ("ch", text("}")),
        ]);
        self.request(method, params)
    }

    fn request(&mut self, method: &str, params: Json) -> Result<Json, String> {
        self.client.request(method, params, &self.replies)
    }

    fn put(&mut self, line: &str) {
        self.text += line;
        self.text += "\n";
    }

    fn command(&mut self, command: &str, source: &str) -> Result<(), String> {
        let (name, rest) = command.split_once(':').unwrap_or((command, ""));
        let rest = rest.trim();
        match name {
            "COMPLETE" => {
                let answer = self.ask("textDocument/completion", rest)?;
                self.put("--------");
                self.items.clear();
                match &answer {
                    Json::Null => self.put("null"),
                    // The protocol allows a list with a flag around the items.
                    Json::Object(_) => {
                        self.items = answer.get("items").map_or(&[][..], Json::list).to_vec();
                    }
                    _ => self.items = answer.list().to_vec(),
                }
                for item in self.items.clone() {
                    self.put(&describe_item(&item));
                }
            }
            "SAVE_COMPLETION_ITEM" => {
                let found = self
                    .items
                    .iter()
                    .find(|item| text_at(item, &["label"]) == rest);
                let missing = || format!("no completion item is called `{rest}`");
                self.saved = Some(found.cloned().ok_or_else(missing)?);
            }
            "RESOLVE_SAVED_ITEM" => {
                let item = self.saved.clone().ok_or("no completion item was saved")?;
                let answer = self.request("completionItem/resolve", item)?;
                self.put("--------");
                if answer == Json::Null {
                    self.put("null");
                } else {
                    self.put(&format!("label: {}", text_at(&answer, &["label"])));
                    self.put(&format!("detail: {}", text_at(&answer, &["detail"])));
                }
            }
            "DISABLE_WORKSPACE_SEARCH" => {
                self.configure("slang.searchInAllWorkspaceDirectories", Json::Bool(false))?;
                self.put("--------");
                self.put("searchInAllWorkspaceDirectories: false");
            }
            "CONFIG" => {
                let (key, value) = setting(rest)?;
                self.configure(&key, value)?;
                self.put("--------");
                self.put(&format!("config: {rest}"));
            }
            "CONFIG_REPULL" => {
                let params = object([("settings", Json::Null)]);
                self.client
                    .notify("workspace/didChangeConfiguration", params)?;
                self.client.wait_for_settings(&self.replies)?;
                self.put("--------");
                self.put("config: re-pulled");
            }
            "ON_TYPE_FORMAT" => {
                let answer = self.ask("textDocument/onTypeFormatting", rest)?;
                let state = if answer == Json::Null {
                    "disabled"
                } else {
                    "enabled"
                };
                self.put("--------");
                self.put(&format!("on-type formatting: {state}"));
            }
            "INLAY" => {
                let end = object([
                    ("line", number(source.lines().count())),
                    ("character", number(0)),
                ]);
                let start = object([("line", number(0)), ("character", number(0))]);
                let params = object([
                    ("textDocument", object([("uri", text(self.uri.clone()))])),
                    ("range", object([("start", start), ("end", end)])),
                ]);
                let answer = self.request("textDocument/inlayHint", params)?;
                self.put("--------");
                self.put("inlay hints:");
                for hint in answer.list() {
                    let label = text_at(hint, &["label"]);
                    self.put(&format!("{} {label}", place(hint, &["position"])));
                }
            }
            "SIGNATURE" => {
                let answer = self.ask("textDocument/signatureHelp", rest)?;
                self.put("--------");
                self.signatures(&answer);
            }
            "HOVER" => {
                let answer = self.ask("textDocument/hover", rest)?;
                self.put("--------");
                if answer == Json::Null {
                    self.put("null");
                } else {
                    let start = place(&answer, &["range", "start"]);
                    let end = place(&answer, &["range", "end"]);
                    self.put(&format!("range: {start} - {end}"));
                    self.put("content:");
                    self.put(text_at(&answer, &["contents", "value"]));
                }
            }
            "RESOLVE" => {
                let position =
                    |character| object([("line", number(5)), ("character", number(character))]);
                let range = object([("start", position(0)), ("end", position(3))]);
                let edit = object([("range", range), ("newText", text("resolveItem"))]);
                let item = object([("label", text("resolveItem")), ("textEdit", edit)]);
                let answer = self.request("completionItem/resolve", item)?;
                self.put("--------");
                if answer == Json::Null {
                    self.put("null");
                } else {
                    let start = place(&answer, &["textEdit", "range", "start"]);
                    let end = place(&answer, &["textEdit", "range", "end"]);
                    self.put(&format!("label: {}", text_at(&answer, &["label"])));
                    let edit = text_at(&answer, &["textEdit", "newText"]);
                    self.put(&format!("textEdit: {edit}"));
                    self.put(&format!("range: {start} - {end}"));
                }
            }
            "DIAGNOSTICS" => {
                self.client.wait_for_messages(&self.replies)?;
                self.put("--------");
                for params in self.client.published.clone() {
                    self.put(text_at(&params, &["uri"]));
                    for message in params.get("diagnostics").map_or(&[][..], Json::list) {
                        let start = place(message, &["range", "start"]);
                        let end = place(message, &["range", "end"]);
                        // Upstream's messages end with a line break of their own.
                        let message = text_at(message, &["message"]);
                        self.put(&format!("{start}-{end} {}", message.trim_end()));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn signatures(&mut self, answer: &Json) {
        if *answer == Json::Null {
            return self.put("null");
        }
        let active = number_at(answer, &["activeSignature"]);
        let parameter = number_at(answer, &["activeParameter"]);
        self.put(&format!("activeParameter: {parameter}"));
        self.put(&format!("activeSignature: {active}"));
        let signatures = answer.get("signatures").map_or(&[][..], Json::list);
        for (index, signature) in signatures.iter().enumerate() {
            let mut line = String::new();
            if index == active {
                line += "(selected) ";
            }
            line += text_at(signature, &["label"]);
            line += ":";
            for parameter in signature.get("parameters").map_or(&[][..], Json::list) {
                let label = parameter.get("label").map_or(&[][..], Json::list);
                let bound =
                    |index: usize| label.get(index).and_then(Json::number).unwrap_or_default();
                line += &format!(" ({},{})", bound(0), bound(1));
            }
            self.put(&line);
            self.put(text_at(signature, &["documentation", "value"]));
        }
    }
}

fn describe_item(item: &Json) -> String {
    let characters = item.get("commitCharacters").map_or(&[][..], Json::list);
    let characters: String = characters
        .iter()
        .filter_map(Json::text)
        .map(|text| if text == " " { "<space>" } else { text })
        .collect();
    let mut line = format!(
        "{}: {} {} {characters}",
        text_at(item, &["label"]),
        number_at(item, &["kind"]),
        text_at(item, &["detail"]),
    );
    if let Some(sort) = item.get("sortText").and_then(Json::text) {
        line += &format!(" sort({sort})");
    }
    line
}

/// Splits `key=value`, where the value is JSON.
fn setting(text: &str) -> Result<(String, Json), String> {
    let (key, value) = text
        .split_once('=')
        .ok_or_else(|| format!("`{text}` is no setting"))?;
    Ok((key.trim().into(), Json::parse(value.trim())?))
}

fn config_replies(source: &str) -> Result<BTreeMap<String, Json>, String> {
    source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("//"))
        .filter_map(|line| line.trim_start().strip_prefix("CONFIG_REPLY:"))
        .map(setting)
        .collect()
}

/// Hides the folders of the machine, as upstream's harness does.
fn redact(text: &str) -> String {
    let lines = text.lines().map(|line| match line.find(".slang") {
        Some(start) => format!("{{REDACTED}}{}\n", &line[start..]),
        None => format!("{line}\n"),
    });
    lines.collect::<String>().trim().to_string() + "\n"
}

/// The URI of a file, as an editor writes it. On Windows, `C:\folder` becomes `file:///C%3A/folder`.
fn uri_of(path: &Path) -> String {
    let mut path = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        path = path.replace('\\', "/");
    }
    let mut uri = "file://".to_string();
    if !path.starts_with('/') {
        uri.push('/');
    }
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri += &format!("%{byte:02X}");
        }
    }
    uri
}

/// A server that runs as a child process, seen through its messages.
struct Client {
    child: Child,
    input: Option<ChildStdin>,
    messages: Receiver<Json>,
    next: usize,
    limit: Duration,
    /// The parameters of every `textDocument/publishDiagnostics` that arrived.
    published: Vec<Json>,
}

impl Client {
    fn start(server: &Path, limit: Duration) -> Result<Self, String> {
        let mut child = Command::new(server)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("{}: {error}", server.display()))?;
        let output = child.stdout.take().ok_or("the server has no output")?;
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            while let Some(message) = read_message(&mut output) {
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        Ok(Client {
            input: child.stdin.take(),
            child,
            messages,
            next: 1,
            limit,
            published: Vec::new(),
        })
    }

    fn send(&mut self, message: Json) -> Result<(), String> {
        let body = message.to_string();
        let input = self.input.as_mut().ok_or("the server has no input")?;
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len())
            .and_then(|()| input.flush())
            .map_err(|error| format!("the server takes no more messages: {error}"))
    }

    fn notify(&mut self, method: &str, params: Json) -> Result<(), String> {
        self.send(object([
            ("jsonrpc", text("2.0")),
            ("method", text(method)),
            ("params", params),
        ]))
    }

    fn receive(&mut self, deadline: Instant) -> Result<Json, String> {
        let left = deadline.saturating_duration_since(Instant::now());
        self.messages
            .recv_timeout(left)
            .map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => "the server does not answer".to_string(),
                mpsc::RecvTimeoutError::Disconnected => "the server ended".to_string(),
            })
    }

    /// Handles a message that is not the answer to a request, and returns its method.
    fn handle(
        &mut self,
        message: &Json,
        replies: &BTreeMap<String, Json>,
    ) -> Result<String, String> {
        let method = text_at(message, &["method"]).to_string();
        let params = message.get("params").unwrap_or(&Json::Null);
        if method == "textDocument/publishDiagnostics" {
            self.published.push(params.clone());
        }
        let Some(id) = message.get("id").filter(|_| !method.is_empty()) else {
            return Ok(method);
        };
        // An editor without a value for a setting answers with null.
        let result = match method.as_str() {
            "workspace/configuration" => {
                let items = params.get("items").map_or(&[][..], Json::list);
                let reply = |item| replies.get(text_at(item, &["section"])).cloned();
                Json::List(
                    items
                        .iter()
                        .map(|item| reply(item).unwrap_or(Json::Null))
                        .collect(),
                )
            }
            _ => Json::Null,
        };
        self.send(object([
            ("jsonrpc", text("2.0")),
            ("id", id.clone()),
            ("result", result),
        ]))?;
        Ok(method)
    }

    fn request(
        &mut self,
        method: &str,
        params: Json,
        replies: &BTreeMap<String, Json>,
    ) -> Result<Json, String> {
        let id = number(self.next);
        self.next += 1;
        self.send(object([
            ("jsonrpc", text("2.0")),
            ("id", id.clone()),
            ("method", text(method)),
            ("params", params),
        ]))?;
        let deadline = Instant::now() + self.limit;
        loop {
            let message = self
                .receive(deadline)
                .map_err(|error| format!("{method}: {error}"))?;
            if message.get("method").is_none() && message.get("id") == Some(&id) {
                if let Some(error) = message.get("error") {
                    return Err(format!("{method}: {error}"));
                }
                return Ok(message.get("result").cloned().unwrap_or(Json::Null));
            }
            self.handle(&message, replies)?;
        }
    }

    fn wait_for(&mut self, method: &str, replies: &BTreeMap<String, Json>) -> Result<(), String> {
        let deadline = Instant::now() + self.limit;
        loop {
            let message = self
                .receive(deadline)
                .map_err(|error| format!("{method}: {error}"))?;
            if self.handle(&message, replies)? == method {
                return Ok(());
            }
        }
    }

    fn wait_for_settings(&mut self, replies: &BTreeMap<String, Json>) -> Result<(), String> {
        self.wait_for("workspace/configuration", replies)
    }

    fn wait_for_messages(&mut self, replies: &BTreeMap<String, Json>) -> Result<(), String> {
        match self.published.is_empty() {
            true => self.wait_for("textDocument/publishDiagnostics", replies),
            false => Ok(()),
        }
    }

    /// Ends the session as the protocol says. A server that does not follow is a failure.
    fn finish(&mut self) -> Result<(), String> {
        self.request("shutdown", Json::Null, &BTreeMap::new())?;
        self.notify("exit", Json::Null)?;
        self.input = None;
        let start = Instant::now();
        while start.elapsed() < self.limit {
            let status = self.child.try_wait().map_err(|error| error.to_string())?;
            if let Some(status) = status {
                return match status.success() {
                    true => Ok(()),
                    false => Err(format!("the server ended with {status}")),
                };
            }
            thread::sleep(Duration::from_millis(1));
        }
        Err("the server does not end".into())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read_message(input: &mut impl BufRead) -> Option<Json> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0; length?];
    input.read_exact(&mut body).ok()?;
    // A message that is not JSON is as bad as none, and the request that waits for it reports that.
    Json::parse(&String::from_utf8_lossy(&body)).ok()
}

/// Writes every type in one way, because `vector<float,3>` and `float3` are names of the same one.
///
/// What stands behind a comma can differ by a blank for the same reason.
pub fn one_spelling(text: &str) -> String {
    let text = text.replace(", ", ",");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some((before, after)) = rest.split_once("vector<") {
        out += before;
        let short = after.split_once('>').and_then(|(inside, behind)| {
            let (of, size) = inside.split_once(',')?;
            let is_plain = of.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                && matches!(size, "1" | "2" | "3" | "4")
                && of.starts_with(|c: char| c.is_ascii_lowercase());
            is_plain.then(|| (format!("{of}{size}"), behind))
        });
        rest = match short {
            Some((name, behind)) => {
                out += &name;
                behind
            }
            None => {
                out += "vector<";
                after
            }
        };
    }
    out + rest
}

/// Compares the text with a golden file, whose first line may ask for one word only.
pub fn golden(expected: &str, actual: &str) -> Result<(), String> {
    let (expected, actual) = (expected.trim(), actual.trim());
    let word = expected
        .strip_prefix("CONTAINS")
        .and_then(|rest| rest.split_whitespace().next());
    if expected == actual || word.is_some_and(|word| actual.contains(word)) {
        return Ok(());
    }
    let mut lines = expected.lines().zip(actual.lines());
    let (number, wanted, found) = (1..)
        .zip(&mut lines)
        .find(|(_, (wanted, found))| wanted != found)
        .map_or((0, "", ""), |(number, (wanted, found))| {
            (number, wanted, found)
        });
    Err(match number {
        0 => "one text goes on where the other one ends\n".into(),
        _ => format!("line {number}: expected `{wanted}`, found `{found}`\n"),
    })
}

/// Reads the golden file of a test.
pub fn expected_text(root: &Path, path: &str) -> Option<String> {
    let bytes = fs::read(root.join(format!("{path}.expected.txt"))).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_messages_by_their_length() {
        let bytes =
            "Content-Length: 9\r\n\r\n{\"a\":\"é\"}Content-Type: x\r\ncontent-length: 2\r\n\r\n[]";
        let bytes = bytes.replace("Length: 9", "Length: 10");
        let mut input = bytes.as_bytes();
        let first = read_message(&mut input).unwrap();
        assert_eq!(first.to_string(), "{\"a\":\"é\"}");
        assert_eq!(read_message(&mut input), Some(Json::List(Vec::new())));
        assert_eq!(read_message(&mut input), None);
    }

    #[test]
    fn hides_the_folders_of_the_machine() {
        let text = "--------\ncontent:\n\n/tmp/a/b.slang(3)\n\n";
        assert_eq!(redact(text), "--------\ncontent:\n\n{REDACTED}.slang(3)\n");
        assert_eq!(
            uri_of(Path::new("/a b/ü.slang")),
            "file:///a%20b/%C3%BC.slang"
        );
        assert_eq!(uri_of(Path::new("C:/a.slang")), "file:///C%3A/a.slang");
    }

    #[test]
    fn compares_with_a_golden_file() {
        assert_eq!(golden("a\nb\n\n", "a\nb"), Ok(()));
        assert_eq!(golden("CONTAINS index", "x\nmy index: 6"), Ok(()));
        assert!(golden("CONTAINS index", "nothing").is_err());
        assert_eq!(
            golden("a\nb", "a\nc").unwrap_err(),
            "line 2: expected `b`, found `c`\n"
        );
        assert!(golden("a\nb", "a").is_err());
    }

    #[test]
    fn a_type_can_be_written_in_two_ways() {
        let one = "f(vector<float,3>[3] a,vector<T, size> b,vector<float,N> c,vector<int,2> d)";
        let other = "f(float3[3] a, vector<T,size> b, vector<float, N> c, int2 d)";
        assert_eq!(one_spelling(one), one_spelling(other));
        assert_ne!(one_spelling("float3"), one_spelling("vector<float,4>"));
    }

    #[test]
    fn describes_answers_as_the_harness_does() {
        let item = r#"{"label":"x","kind":6,"detail":"float","commitCharacters":[","," "],"sortText":"0:x"}"#;
        let item = Json::parse(item).unwrap();
        assert_eq!(describe_item(&item), "x: 6 float ,<space> sort(0:x)");
        assert_eq!(
            setting("slang.a = [1]").unwrap(),
            ("slang.a".into(), Json::List(vec![Json::Number(1.0)]))
        );
        assert!(setting("slang.a").is_err());
    }
}
