//! Mouse e teclado, contra o desktop simulado.

mod common;

use std::time::{Duration, Instant};

use common::{Home, Raw, Server, magenta_near};
use serde_json::{Value, json};

/// Centros na vista de 1280 x 800.
const NOME: (u32, u32) = (190, 105);
const VOLUME: [(u32, u32); 2] = [(80, 179), (260, 179)];
const LISTA: (u32, u32) = (200, 395);
/// Da parada até a resposta.
const STOP_LIMIT: Duration = Duration::from_millis(200);

fn at((x, y): (u32, u32)) -> Value {
    json!({"x": x, "y": y})
}

fn click_name() -> Value {
    json!({"x": NOME.0, "y": NOME.1, "screen": false})
}

/// Todos os eventos, inclusive a entrada crua, sem a hora.
fn everything(home: &Home) -> Vec<String> {
    std::fs::read_to_string(home.0.join("fake-events.log"))
        .unwrap()
        .lines()
        .filter_map(|line| Some(line.split_once(' ')?.1.to_owned()))
        .collect()
}

/// Para a chamada assim que aparecer um evento com `start` e devolve o erro.
fn stop_during(raw: &mut Raw, tool: &str, args: Value, start: &str) -> String {
    raw.call(9, tool, args);
    while !everything(&raw.home)
        .iter()
        .any(|event| event.starts_with(start))
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    let stopped = Instant::now();
    std::fs::write(raw.home.0.join("STOP"), "").unwrap();
    let answer = loop {
        let answer = raw.read();
        if answer["id"] == 9 {
            break answer;
        }
    };
    let took = stopped.elapsed();
    assert!(took <= STOP_LIMIT, "{tool} parou em {took:?}");
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("stopped: "), "{text}");
    assert_eq!(
        everything(&raw.home).last().unwrap(),
        "input: release",
        "{tool} solta tudo"
    );
    text.to_owned()
}

#[test]
fn a_stop_in_the_middle_of_a_long_text_leaves_only_part_of_it() {
    let mut raw = Raw::initialized("slow");
    raw.call(1, "click", click_name());
    let text = "abcde".repeat(1000);
    let error = stop_during(&mut raw, "type", json!({"text": text}), "fixture: text");
    let typed = raw.home.events().pop().unwrap();
    let typed = typed.trim_start_matches("fixture: text ");
    assert!(typed.len() < 5000 && text.starts_with(typed));
    assert!(
        error.ends_with(&format!("saíram {} de 5000 caracteres", typed.len())),
        "{error}"
    );
}

#[test]
fn a_stop_in_the_middle_of_a_drag_releases_the_button() {
    let mut raw = Raw::initialized("slow");
    let args = json!({"from": at(VOLUME[0]), "to": at(VOLUME[1]), "duration_ms": 2000});
    stop_during(&mut raw, "drag", args, "fixture: drag Volume");
    let events = everything(&raw.home);
    assert!(events.contains(&"input: down left".to_owned()));
    assert!(!events.contains(&"input: up left".to_owned()));
    let volume: u32 = raw
        .home
        .events()
        .pop()
        .unwrap()
        .trim_start_matches("fixture: drag Volume ")
        .parse()
        .unwrap();
    assert!(volume < 80, "{volume}");
}

#[test]
fn a_stop_in_the_middle_of_a_repeated_key_leaves_the_rest_out() {
    let mut raw = Raw::initialized("slow");
    let args = json!({"combo": "down", "repeat": 100});
    let error = stop_during(&mut raw, "key", args, "fixture: key down");
    let sent = raw.home.events().len();
    assert!((1..100).contains(&sent), "{sent}");
    assert!(
        error.ends_with(&format!("saíram {sent} de 100 vezes")),
        "{error}"
    );
}

#[test]
fn fifty_pairs_of_click_and_type_arrive_in_order() {
    let mut raw = Raw::initialized("");
    for pair in 0..50 {
        raw.call(2 * pair + 1, "click", click_name());
        let text = format!("{pair};");
        raw.call(2 * pair + 2, "type", json!({"text": text, "screen": false}));
    }
    for _ in 0..100 {
        assert_eq!(raw.read()["result"]["isError"], false);
    }
    let mut expected = String::new();
    let events: Vec<String> = everything(&raw.home)
        .into_iter()
        .map(|event| event.split(" 190").next().unwrap().to_owned())
        .collect();
    let wanted: Vec<String> = (0..50)
        .flat_map(|pair| {
            expected.push_str(&format!("{pair};"));
            [
                "input: click".to_owned(),
                format!("fixture: text {expected}"),
            ]
        })
        .collect();
    assert_eq!(events, wanted);
}

#[test]
fn what_the_layout_lacks_is_refused_before_the_first_key() {
    let server = Server::fake("uslayout", &[]);
    server.call("click", click_name());
    let text = format!("{}ção", "a".repeat(30));
    let refused = server.call("type", json!({"text": text}));
    assert!(
        refused.text.starts_with("unsupported: ")
            && refused.text.contains("caractere 31 ")
            && refused.text.contains("set_value")
            && refused.text.contains("saíram 0 de 33"),
        "{}",
        refused.text
    );
    assert!(server.home.events().is_empty());
    let typed = server.call("type", json!({"text": "plain"}));
    assert!(typed.text.starts_with("digitei 5 caracteres · vista"));
    let status = server.call("status", json!({})).text;
    assert!(status.contains("type: parcial"), "{status}");
}

#[test]
fn emoji_and_composed_accents_arrive_whole() {
    let server = Server::fake("", &[]);
    server.call("click", click_name());
    let family = "👨‍👩‍👧‍👦";
    let text = format!("{}{family}{}e\u{301} 日本", "a".repeat(17), "b".repeat(12));
    assert!(!server.call("type", json!({"text": text})).failed);
    let events = server.home.events();
    let pieces: Vec<&str> = events
        .iter()
        .map(|event| event.trim_start_matches("fixture: text "))
        .collect();
    assert_eq!(*pieces.last().unwrap(), text);
    assert!(pieces.len() > 1, "saiu em pedaços");
    for piece in pieces {
        let rest = &text[piece.len()..];
        assert!(!rest.starts_with(['\u{301}', '\u{200D}']), "{piece}");
    }
    let enter = server.call("type", json!({"text": "\r\n"}));
    assert_eq!(server.home.events().last().unwrap(), "fixture: key enter");
    assert!(enter.text.starts_with("digitei 1 "), "{}", enter.text);
}

#[test]
fn keys_and_shortcuts() {
    let server = Server::fake("", &[]);
    server.call("click", click_name());
    server.call("type", json!({"text": "velho"}));
    server.call("key", json!({"combo": "Cmd+A"}));
    server.call("key", json!({"combo": "backspace"}));
    let answer = server.call("key", json!({"combo": "ctrl+shift+T", "repeat": 3}));
    assert!(
        answer.text.starts_with("tecla ctrl+shift+t, 3 vez(es) · "),
        "{}",
        answer.text
    );
    let typed = server.home.events();
    let start = typed
        .iter()
        .position(|event| event == "fixture: key meta+a")
        .unwrap();
    assert_eq!(
        typed[start..],
        [
            "fixture: key meta+a",
            "fixture: key backspace",
            "fixture: text ",
            "fixture: key ctrl+shift+t",
            "fixture: key ctrl+shift+t",
            "fixture: key ctrl+shift+t",
        ]
    );
    for combo in [
        "ctrl+alt+shift+esc",
        "cmd+shift+option+ctrl+Escape",
        "ctrl+nada",
    ] {
        let refused = server.call("key", json!({"combo": combo}));
        assert!(
            refused.text.starts_with("invalid_argument: "),
            "{}",
            refused.text
        );
    }
    assert_eq!(server.home.events(), typed);
}

#[test]
fn clicks_with_every_button_count_and_modifier() {
    let server = Server::fake("", &[]);
    let click = |more: Value| {
        let mut args = json!({"target": "button[name='Alvo C']", "screen": false});
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        server.call("click", args)
    };
    click(json!({"button": "right", "count": 2}));
    click(json!({"button": "middle", "count": 3, "held": ["cmd", "Shift"]}));
    let bad = click(json!({"held": ["enter"]}));
    assert!(bad.text.starts_with("invalid_argument: "), "{}", bad.text);
    click(json!({}));
    assert_eq!(
        everything(&server.home)
            .into_iter()
            .filter(|event| event.starts_with("input: "))
            .collect::<Vec<_>>(),
        [
            "input: click 360.0,280.0 right 2 ",
            "input: click 360.0,280.0 middle 3 meta+shift",
            "input: release",
            // Nada ficou preso depois do erro.
            "input: click 360.0,280.0 left 1 ",
        ]
    );
}

#[test]
fn moves_drags_and_scrolls() {
    let server = Server::fake("", &[]);
    let moved = server.call("move", at((900, 600)));
    assert!(moved.text.starts_with("ponteiro em 900,600 · "));
    assert!(magenta_near(&moved.image.unwrap(), 900, 600) > 30);
    assert!(server.home.clicks().is_empty());

    let dragged = server.call("drag", json!({"from": at(VOLUME[0]), "to": at(VOLUME[1])}));
    assert!(
        dragged.text.starts_with("arrasto de 80,179 a 260,179 · "),
        "{}",
        dragged.text
    );
    let events = server.home.events();
    assert!(events.len() > 5, "em passos: {events:?}");
    assert_eq!(events.last().unwrap(), "fixture: drag Volume 75");
    assert_eq!(everything(&server.home).last().unwrap(), "input: up left");

    let mut args = at(LISTA);
    args["dy"] = json!(5);
    let scrolled = server.call("scroll", args.clone());
    assert!(!scrolled.failed, "{}", scrolled.text);
    assert_eq!(server.home.events().last().unwrap(), "fixture: scroll 6");
    args["dy"] = json!(-2);
    server.call("scroll", args);
    assert_eq!(server.home.events().last().unwrap(), "fixture: scroll 4");
    let nowhere = server.call("scroll", at(LISTA));
    assert!(nowhere.text.starts_with("invalid_argument: "));
}

#[test]
fn type_with_a_target_focuses_it_and_never_writes_in_another_window() {
    let server = Server::fake("", &[]);
    let args = json!({"text": "olá", "target": "text_field[name='Nome']", "app": "fixture"});
    assert!(!server.call("type", args).failed);
    assert_eq!(server.home.events(), ["fixture: text olá"]);

    server.call("click", json!({"target": "button[name='Segunda janela']"}));
    let before = server.home.events();
    let other = json!({
        "text": "perdido",
        "target": "text_field[name='Nome']",
        "window": "deskgrip Fixture"
    });
    let refused = server.call("type", other);
    assert!(
        refused.text.starts_with("unsupported: ") && refused.text.contains("foco"),
        "{}",
        refused.text
    );
    assert_eq!(server.home.events(), before);
}
