//! Janelas, aplicativos, área de transferência e sessão, contra o desktop simulado.

mod common;

use common::Server;
use serde_json::{Value, json};

const TITLE: &str = "deskgrip Fixture";

fn ok(server: &Server, tool: &str, args: Value) -> String {
    let answer = server.call(tool, args);
    assert!(!answer.failed, "{tool}: {}", answer.text);
    answer.text
}

fn refused(server: &Server, tool: &str, args: Value, code: &str) -> String {
    let answer = server.call(tool, args.clone());
    assert!(
        answer.failed && answer.text.starts_with(&format!("{code}: ")),
        "{tool} {args}: {}",
        answer.text
    );
    answer.text
}

fn list(server: &Server) -> String {
    ok(server, "windows", json!({"action": "list"}))
}

#[test]
fn the_seven_actions_change_the_window() {
    let server = Server::fake("", &[]);
    ok(&server, "screen", json!({}));
    let line = list(&server);
    let id = line.lines().nth(1).unwrap().split(' ').next().unwrap();
    assert_eq!(
        line,
        format!(
            "vista 1 · imagem 1280x800\n{id} \"{TITLE}\" · fixture (4242) · @40,40 640x480 · em foco"
        )
    );
    let act = |mut args: Value| {
        args["window"] = json!(id);
        act_on(&server, args);
    };
    let place = |wanted: &str| {
        let list = list(&server);
        assert!(list.contains(wanted), "{wanted}: {list}");
    };
    act(json!({"action": "move", "x": 200, "y": 100, "view": 1}));
    place("@200,100 640x480");
    act(json!({"action": "resize", "width": 500, "height": 300}));
    place("@200,100 500x300");
    act(json!({"action": "maximize"}));
    place("@0,0 1280x800");
    act(json!({"action": "restore"}));
    place("@200,100 500x300");
    act(json!({"action": "minimize"}));
    place("· minimizada");
    act(json!({"action": "focus"}));
    place("· em foco");
    act(json!({"action": "close"}));
    assert_eq!(list(&server), "vista 1 · imagem 1280x800");
}

fn act_on(server: &Server, args: Value) {
    let answer = server.call("windows", args);
    assert!(!answer.failed, "{}", answer.text);
    assert!(answer.image.is_some(), "a ação devolve a tela");
}

#[test]
fn a_window_is_found_by_part_of_the_title_and_two_are_ambiguous() {
    let server = Server::fake("", &[]);
    ok(&server, "screen", json!({}));
    ok(
        &server,
        "click",
        json!({"target": "button[name='Segunda janela']"}),
    );
    let both = refused(
        &server,
        "windows",
        json!({"action": "focus", "window": "fixture"}),
        "ambiguous",
    );
    assert!(both.contains(TITLE) && both.contains("Fixture 2"), "{both}");
    ok(
        &server,
        "windows",
        json!({"action": "close", "window": "ture 2"}),
    );
    refused(
        &server,
        "windows",
        json!({"action": "close", "window": "ture 2"}),
        "not_found",
    );
}

/// A imagem reduzida à metade: mover para o pixel que a lista mostrou não tira a
/// janela do lugar.
#[test]
fn places_are_pixels_of_the_last_image() {
    let server = Server::fake("two_monitors", &[]);
    ok(&server, "screen", json!({"max_edge": 640}));
    assert!(list(&server).contains("@20,20 320x240"));
    let to = json!({"action": "move", "window": TITLE, "x": -300, "y": 50, "view": 1});
    ok(&server, "windows", to);
    assert!(list(&server).contains("@-300,50 320x240"));
    let old = json!({"action": "move", "window": TITLE, "x": 0, "y": 0, "view": 9});
    refused(&server, "windows", old, "invalid_argument");
}

#[test]
fn opens_and_quits_the_application() {
    let server = Server::fake("", &[]);
    let list = || ok(&server, "apps", json!({"action": "list"}));
    assert_eq!(list(), "fixture (4242) · na frente");
    let quit = ok(&server, "apps", json!({"action": "quit", "name": "4242"}));
    assert!(
        quit.starts_with("fixture (4242) encerrado · vista"),
        "{quit}"
    );
    assert_eq!(list(), "");
    let gone = json!({"action": "quit", "name": "fixture"});
    refused(&server, "apps", gone, "not_found");
    let open = json!({"action": "open", "name": "/pasta/fixture", "args": ["--opcao"]});
    let open = ok(&server, "apps", open);
    assert!(open.starts_with("abri fixture (4242) · vista"), "{open}");
    refused(
        &server,
        "apps",
        json!({"action": "open", "name": "nenhum"}),
        "not_found",
    );
}

#[test]
fn the_clipboard_goes_and_comes_back_without_reaching_the_log() {
    let server = Server::fake("", &[]);
    let get = json!({"action": "get"});
    assert_eq!(
        ok(&server, "clipboard", get.clone()),
        "a área de transferência não tem texto"
    );
    let text = "ação 👩‍💻 ✓";
    let set = server.call("clipboard", json!({"action": "set", "text": text}));
    assert!(!set.failed && set.image.is_none(), "{}", set.text);
    assert_eq!(ok(&server, "clipboard", get), text);
    assert!(!server.home.log().contains("ação"));
}

#[test]
fn read_only_lists_and_reads_but_does_not_act() {
    let server = Server::fake("", &["--read-only"]);
    list(&server);
    ok(&server, "apps", json!({"action": "list"}));
    ok(&server, "clipboard", json!({"action": "get"}));
    for (tool, args) in [
        ("windows", json!({"action": "close", "window": TITLE})),
        ("apps", json!({"action": "quit", "name": "fixture"})),
        ("clipboard", json!({"action": "set", "text": "a"})),
    ] {
        refused(&server, tool, args, "read_only");
    }
    assert!(list(&server).contains(TITLE));
}

#[test]
fn a_password_prompt_blocks_what_acts_and_nothing_else() {
    let server = Server::fake("prompt", &[]);
    list(&server);
    let close = json!({"action": "close", "window": TITLE});
    let text = refused(&server, "windows", close, "blocked_by_system");
    assert!(text.contains("SecurityAgent"), "{text}");
}

#[test]
fn without_a_screen_only_status_answers() {
    let server = Server::fake("headless", &[]);
    let status = ok(&server, "status", json!({}));
    assert!(status.contains("sessão: sem tela"), "{status}");
    assert!(
        status.contains("click: indisponível; esta sessão não tem tela"),
        "{status}"
    );
    for (tool, args) in [
        ("screen", json!({})),
        ("click", json!({"x": 1, "y": 1})),
        ("windows", json!({"action": "list"})),
        ("clipboard", json!({"action": "get"})),
        (
            "batch",
            json!({"actions": [{"tool": "key", "args": {"combo": "a"}}]}),
        ),
    ] {
        refused(&server, tool, args, "unsupported");
    }
}

#[test]
fn a_window_whose_place_is_unknown_says_so() {
    let server = Server::fake("unplaced", &[]);
    let list = server.call("windows", json!({"action": "list"})).text;
    assert!(
        list.ends_with("\n1 \"deskgrip Fixture\" · fixture (4242) · lugar desconhecido · em foco"),
        "{list}"
    );
    let screen = server.call("screen", json!({"window": "1"}));
    assert_eq!(
        screen.text,
        "unsupported: não pude determinar o lugar da janela na tela; peça `screen` do monitor"
    );
    assert!(server.call("status", json!({})).text.contains("vista 0"));
}
