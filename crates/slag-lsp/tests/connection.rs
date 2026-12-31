//! How a connection starts and ends, and how the server learns about files, folders and settings.

use crate::common::{Editor, about, apply, json, uri};
use slag_lsp::Json;

const MAIN: &str = "/work/main.slang";

#[test]
fn a_connection_starts_and_ends_in_order() {
    let mut e = Editor::unstarted(&[]);
    let early = e.refused("textDocument/hover", "{}");
    assert!(early.contains("'initialize' comes first"), "{early}");
    let answer = e.ask("initialize", r#"{"capabilities":{}}"#);
    let can = answer.get("capabilities").unwrap();
    assert_eq!(can.get("hoverProvider"), Some(&Json::Bool(true)));
    assert_eq!(answer.text_at(&["serverInfo", "name"]), Some("slagd"));
    let unknown = e.refused("textDocument/unheardOf", "{}");
    assert!(unknown.contains("textDocument/unheardOf"), "{unknown}");
    assert_eq!(e.ask("shutdown", "null"), Json::Null);
    e.refused("textDocument/hover", "{}");
    assert_eq!(e.server.exit(), None);
    e.tell("exit", "null");
    assert_eq!(e.server.exit(), Some(0));
}

#[test]
fn an_end_without_a_goodbye_is_a_failure() {
    let mut e = Editor::new(&[]);
    e.tell("exit", "null");
    assert_eq!(e.server.exit(), Some(1));
}

#[test]
fn text_that_is_no_message_gets_an_error() {
    let mut e = Editor::new(&[]);
    e.server.push("{oops");
    let said = e.server.work(&mut e.machine);
    assert_eq!(
        json(&said[0]).at(&["error", "code"]).unwrap().to_string(),
        "-32700"
    );
}

#[test]
fn a_question_can_be_withdrawn() {
    let mut e = Editor::new(&[]);
    let question = r#"{"jsonrpc":"2.0","id":"q","method":"textDocument/hover","params":{}}"#;
    e.server.push(question);
    let withdraw = r#"{"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":"q"}}"#;
    e.server.push(withdraw);
    let said = e.server.work(&mut e.machine);
    assert_eq!(
        json(&said[0]).at(&["error", "code"]).unwrap().to_string(),
        "-32800"
    );
}

#[test]
fn changes_apply_to_the_text_in_the_editor() {
    let mut e = Editor::new(&[(MAIN, "int old;")]);
    e.open(MAIN, "int a; // ä😀\nint b = a;\n");
    let range = r#"{"start":{"line":0,"character":4},"end":{"line":0,"character":5}}"#;
    e.change(MAIN, &format!(r#"{{"range":{range},"text":"count"}}"#));
    let place = r#"{"line":0,"character":4}"#;
    let found = e.at("hover", MAIN, place);
    let text = found.text_at(&["contents", "value"]).unwrap();
    assert!(text.contains("(global variable) int count"), "{text}");
    assert_eq!(e.mistakes(MAIN), ["2:E30015"]);
}

#[test]
fn mistakes_are_shown_after_a_pause_and_disappear() {
    let mut e = Editor::new(&[]);
    e.open(MAIN, "int f() { return x; }\n");
    assert_eq!(
        e.times("textDocument/publishDiagnostics"),
        0,
        "only after a pause"
    );
    assert_eq!(e.mistakes(MAIN), ["1:E30015"]);
    e.write(MAIN, "int f() { return 1; }\n");
    assert_eq!(e.mistakes(MAIN), Vec::<String>::new());
    e.write(MAIN, "int f() { return x; }\n");
    e.wait();
    let place = uri(MAIN);
    e.tell(
        "textDocument/didClose",
        &format!(r#"{{"textDocument":{{"uri":"{place}"}}}}"#),
    );
    assert_eq!(e.mistakes(MAIN), Vec::<String>::new(), "it is closed");
}

#[test]
fn a_mistake_shows_the_places_that_belong_to_it() {
    let mut e = Editor::new(&[]);
    e.open(MAIN, "struct A { int x; }\nstruct A { int y; }\n");
    e.wait();
    let last = e.heard.last().unwrap().to_string();
    assert!(last.contains("relatedInformation"), "{last}");
    assert!(last.contains(r#""source":"slag""#), "{last}");
}

#[test]
fn a_mistake_in_another_file_is_shown_there() {
    let mut e = Editor::new(&[("/work/lib/part.slang", "public int f() { return y; }\n")]);
    e.open(MAIN, "import part;\nint g() { return f(); }\n");
    assert_eq!(e.mistakes("/work/lib/part.slang"), ["1:E30015"]);
    // The file on the disk changes, and the editor says so.
    let text = "public int f() { return 2; }\n";
    e.machine
        .files
        .insert("/work/lib/part.slang".into(), text.into());
    let place = uri("/work/lib/part.slang");
    e.tell(
        "workspace/didChangeWatchedFiles",
        &format!(r#"{{"changes":[{{"uri":"{place}","type":2}}]}}"#),
    );
    assert_eq!(e.mistakes("/work/lib/part.slang"), Vec::<String>::new());
}

#[test]
fn a_part_of_a_module_is_checked_with_the_others() {
    let mut e = Editor::new(&[(
        "/work/shapes.slang",
        "module shapes;\n__include area;\nint size() { return 2; }\n",
    )]);
    e.open(
        "/work/area.slang",
        "implementing shapes;\nint area() { return size() * size(); }\n",
    );
    assert_eq!(e.mistakes("/work/area.slang"), Vec::<String>::new());
}

#[test]
fn an_open_file_wins_over_the_one_on_the_disk() {
    let mut e = Editor::new(&[("/work/part.slang", "public int f() { return 1; }\n")]);
    e.open(MAIN, "import part;\nint g() { return h(); }\n");
    assert_eq!(e.mistakes(MAIN), ["2:E30015"]);
    e.open("/work/part.slang", "public int h() { return 1; }\n");
    assert_eq!(e.mistakes(MAIN), Vec::<String>::new());
}

#[test]
fn a_new_file_ends_the_search_for_it() {
    let mut e = Editor::new(&[]);
    e.open(MAIN, "import part;\n");
    assert_eq!(e.mistakes(MAIN).len(), 1);
    e.machine
        .files
        .insert("/work/new/part.slang".into(), "module part;\n".into());
    e.tell(
        "workspace/didChangeWatchedFiles",
        r#"{"changes":[{"uri":"file:///work/new/part.slang","type":1}]}"#,
    );
    assert_eq!(e.mistakes(MAIN), Vec::<String>::new());
}

#[test]
fn typing_reads_no_file_again() {
    let mut e = Editor::new(&[("/work/part.slang", "public int f() { return 1; }\n")]);
    let (text, place) = crate::common::cursor("import part;\nint g() { return ¦f(); }\n");
    e.open(MAIN, &text);
    e.at("hover", MAIN, &place);
    let before = e.machine.reads;
    e.write(MAIN, &(text + "\n"));
    let answer = e.at("hover", MAIN, &place);
    assert!(
        answer
            .text_at(&["contents", "value"])
            .unwrap()
            .contains("f()")
    );
    assert_eq!(e.machine.reads, before);
}

#[test]
fn the_server_asks_for_the_settings_and_takes_the_answer() {
    let mut e = Editor::unstarted(&[]);
    e.ask("initialize", r#"{"capabilities":{},"rootPath":"/work"}"#);
    e.tell("initialized", "{}");
    let asks = |m: &&Json| m.text_at(&["method"]) == Some("workspace/configuration");
    let question = e.heard.iter().find(asks).unwrap().clone();
    let items = question.at(&["params", "items"]).unwrap().list();
    let values = items
        .iter()
        .map(|i| match i.text_at(&["section"]).unwrap() {
            "slang.predefinedMacros" => r#"["WIDTH=4"]"#,
            _ => "null",
        });
    let values = values.collect::<Vec<_>>().join(",");
    let id = question.get("id").unwrap();
    e.server.push(&format!(
        r#"{{"jsonrpc":"2.0","id":{id},"result":[{values}]}}"#
    ));
    e.open(MAIN, "int a = WIDTH;\n");
    assert_eq!(e.mistakes(MAIN), Vec::<String>::new());
}

#[test]
fn folders_to_search_come_from_the_settings_and_from_the_editor() {
    let files = [
        ("/elsewhere/far.slang", "module far;\n"),
        ("/work/deep/down/near.slang", "module near;\n"),
        ("/work/.hidden/secret.slang", "module secret;\n"),
    ];
    let mut e = Editor::new(&files);
    e.open(MAIN, "import near;\nimport far;\nimport secret;\n");
    assert_eq!(e.mistakes(MAIN), ["2:E00001", "3:E00001"]);
    e.choose(r#"{"slang":{"additionalSearchPaths":["/elsewhere"],"searchInAllWorkspaceDirectories":false}}"#);
    assert_eq!(e.mistakes(MAIN), ["1:E00001", "3:E00001"]);
}

#[test]
fn files_are_found_by_the_paths_of_windows() {
    let files = [
        ("c:/work/deep/near.slang", "module near;\n"),
        ("c:/lib/far.slang", "module far;\n"),
        ("//machine/share/other.slang", "module other;\n"),
    ];
    let main = "/c:/work/main.slang";
    for root in [
        r#""workspaceFolders":[{"uri":"file:///c%3A/work","name":"work"}]"#,
        r#""rootUri":"file:///c%3A/work""#,
        r#""rootPath":"c:\\work""#,
    ] {
        let mut e = Editor::unstarted(&files);
        e.ask("initialize", &format!(r#"{{"capabilities":{{}},{root}}}"#));
        e.open(main, "import near;\nimport far;\nimport other;\n");
        assert_eq!(e.mistakes(main), ["2:E00001", "3:E00001"], "{root}");
        e.choose(r#"{"slang":{"additionalSearchPaths":["c:\\lib","\\\\machine\\share"]}}"#);
        assert_eq!(e.mistakes(main), Vec::<String>::new(), "{root}");
    }
    // The files beside one that another machine shares are found as well.
    let mut e = Editor::new(&files);
    e.open("machine/share/main.slang", "import other;\nimport far;\n");
    assert_eq!(e.mistakes("machine/share/main.slang"), ["2:E00001"]);
}

#[test]
fn a_wrong_setting_is_reported() {
    let mut e = Editor::new(&[]);
    e.choose(r#"{"slang.predefinedLanguageVersion":"1999"}"#);
    let said = e
        .heard
        .iter()
        .find(|m| m.text_at(&["method"]) == Some("window/logMessage"));
    let text = said.unwrap().text_at(&["params", "message"]).unwrap();
    assert!(text.contains("'1999' is unknown"), "{text}");
}

#[test]
fn formatting_only_moves_what_was_asked_for() {
    let source = "int  a;\nint  b;\n";
    let mut e = Editor::new(&[("/work/.clang-format", "")]);
    e.open(MAIN, source);
    let whole = about(MAIN, "null", r#","options":{}"#);
    let nothing = e.ask("textDocument/formatting", &whole);
    assert_eq!(nothing.list(), [], "without the program");
    e.machine.formatter = Some(|args, _| {
        assert!(args.contains(&"--style=file".to_string()), "{args:?}");
        "<replacement offset='3' length='2'> </replacement>\n<replacement offset='7' length='1'>&#10;&#10;</replacement>\n<replacement offset='11' length='2'> </replacement>".into()
    });
    let edits = e.ask("textDocument/formatting", &whole);
    assert_eq!(apply(source, &edits), "int a;\n\nint b;\n");
    let typed = about(
        MAIN,
        r#"{"line":0,"character":7}"#,
        r#","ch":";","options":{}"#,
    );
    let edits = e.ask("textDocument/onTypeFormatting", &typed);
    assert_eq!(
        apply(source, &edits),
        "int a;\nint  b;\n",
        "nothing behind the cursor moves"
    );
    e.choose(r#"{"slang.format.enableFormatOnType":false}"#);
    assert_eq!(e.ask("textDocument/onTypeFormatting", &typed), Json::Null);
}
