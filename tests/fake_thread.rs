//! O fio de ponta a ponta contra o desktop simulado: o executável de verdade,
//! falando MCP com um cliente de verdade.

mod common;

use std::time::{Duration, Instant};

use common::{Home, Raw, Server, magenta_near};
use serde_json::{Value, json};

/// Centros, em pixels da vista de 1280 x 800, dos alvos da janela simulada.
const TARGETS: [(&str, u32, u32); 5] = [
    ("Alvo NO", 52, 52),
    ("Alvo NE", 668, 52),
    ("Alvo SO", 52, 508),
    ("Alvo SE", 668, 508),
    ("Alvo C", 360, 280),
];
const SOMAR: (u32, u32) = (290, 66);

fn click_somar() -> Value {
    json!({"x": SOMAR.0, "y": SOMAR.1})
}

fn quiet(x: u32, y: u32) -> Value {
    json!({"x": x, "y": y, "screen": false})
}

#[test]
fn speaks_the_old_and_the_new_cycle() {
    for version in ["2025-06-18", "2025-11-25"] {
        let mut raw = Raw::fake("");
        let answer = raw.initialize(version);
        assert_eq!(answer["result"]["protocolVersion"], version);
        assert_eq!(answer["result"]["serverInfo"]["name"], "deskgrip");
        raw.request(1, "tools/list", json!({}));
        assert_eq!(raw.read()["result"]["tools"].as_array().unwrap().len(), 15);
        raw.call(2, "screen", json!({}));
        assert_eq!(raw.read()["result"]["content"][1]["type"], "image");
    }

    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "teste", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    let mut raw = Raw::fake("");
    raw.request(1, "server/discover", json!({"_meta": meta}));
    let answer = raw.read().to_string();
    assert!(
        answer.contains("2026-07-28") && answer.contains("deskgrip"),
        "{answer}"
    );
    raw.request(2, "tools/list", json!({"_meta": meta}));
    assert_eq!(raw.read()["result"]["tools"].as_array().unwrap().len(), 15);
    raw.request(
        3,
        "tools/call",
        json!({"_meta": meta, "name": "status", "arguments": {}}),
    );
    let status = raw.read();
    let text = status["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("deskgrip "), "{text}");
}

#[test]
fn lists_fifteen_tools_with_a_schema() {
    let server = Server::fake("", &[]);
    let tools = server.tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "status",
            "screen",
            "tree",
            "wait",
            "click",
            "move",
            "drag",
            "scroll",
            "type",
            "key",
            "element",
            "windows",
            "apps",
            "clipboard",
            "batch"
        ]
    );
    for tool in &tools {
        assert_eq!(tool.input_schema["type"], "object", "{}", tool.name);
        assert!(tool.description.is_some());
    }
}

#[test]
fn read_only_hides_and_refuses_what_acts() {
    let server = Server::fake("", &["--read-only"]);
    let tools = server.tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "status",
            "screen",
            "tree",
            "wait",
            "windows",
            "apps",
            "clipboard"
        ]
    );
    let refused = server.call("click", click_somar());
    assert!(
        refused.failed && refused.text.starts_with("read_only: "),
        "{}",
        refused.text
    );
    assert!(!server.call("screen", json!({})).failed);
    assert!(server.home.events().is_empty());
}

#[test]
fn a_click_answers_with_the_new_screen() {
    let server = Server::fake("", &[]);
    let screen = server.call("screen", json!({}));
    assert_eq!(
        screen.text,
        "vista 1 · imagem 1280x800 = desktop 0,0 1280x800"
    );
    let before = screen.image.unwrap();
    assert_eq!(before.dimensions(), (1280, 800));

    let click = server.call("click", json!({"x": SOMAR.0, "y": SOMAR.1, "view": 1}));
    assert_eq!(click.text, "clique em 290,66 · vista 1 · imagem 1280x800");
    let after = click.image.unwrap();
    assert!(
        magenta_near(&after, SOMAR.0, SOMAR.1) > 30,
        "cursor no alvo"
    );
    assert_eq!(magenta_near(&before, SOMAR.0, SOMAR.1), 0);
    // O rótulo `Contagem` mudou de cor: a imagem é de depois do clique.
    assert_ne!(before.get_pixel(100, 65), after.get_pixel(100, 65));
    assert_eq!(server.home.events(), ["fixture: click Somar left 1"]);

    let silent = server.call("click", quiet(SOMAR.0, SOMAR.1));
    assert!(silent.image.is_none() && !silent.failed);
    let plain = server
        .call("screen", json!({"cursor": false}))
        .image
        .unwrap();
    assert_eq!(magenta_near(&plain, SOMAR.0, SOMAR.1), 0);
}

#[test]
fn a_click_by_name_finds_the_element() {
    let server = Server::fake("two_monitors", &[]);
    let by_name = json!({"target": "button[name='Somar']"});
    assert!(!server.call("click", by_name.clone()).failed);
    assert_eq!(server.home.events(), ["fixture: click Somar left 1"]);

    let refused = |args: Value| server.call("click", args).text;
    let twins = refused(json!({"target": "button[name='Duplicado']"}));
    assert!(twins.starts_with("ambiguous: ") && twins.matches("\"Duplicado\" @").count() == 2);
    assert!(refused(json!({"target": "button[name='Nenhum']"})).starts_with("not_found: "));

    server.call("screen", json!({"monitor": 1}));
    let outside = refused(by_name);
    assert!(
        outside.starts_with("not_found: ") && outside.contains("fora da vista"),
        "{outside}"
    );
    assert_eq!(server.home.events().len(), 1);
}

#[test]
fn a_batch_of_five_clicks_returns_one_image() {
    let server = Server::fake("", &[]);
    let step = json!({"tool": "click", "args": click_somar()});
    let answer = server.call("batch", json!({"actions": vec![step.clone(); 5]}));
    assert!(!answer.failed, "{}", answer.text);
    assert_eq!(answer.image.unwrap().dimensions(), (1280, 800));
    assert_eq!(answer.text.matches("clique em 290,66").count(), 5);
    assert_eq!(server.home.events().len(), 5);

    let broken = server.call(
        "batch",
        json!({"actions": [step, {"tool": "click", "args": {"x": 9000, "y": 1}}, step, step]}),
    );
    assert!(broken.failed && broken.image.is_some());
    assert!(
        broken.text.contains("2. click: invalid_argument: "),
        "{}",
        broken.text
    );
    assert!(
        broken.text.contains("não rodaram: 3 a 4"),
        "{}",
        broken.text
    );
    assert_eq!(server.home.events().len(), 6);

    let nested = json!({"actions": [{"tool": "batch", "args": {"actions": [step]}}]});
    assert!(
        server
            .call("batch", nested)
            .text
            .starts_with("invalid_argument: ")
    );
    let too_many = json!({"actions": vec![step; 51]});
    assert!(
        server
            .call("batch", too_many)
            .text
            .starts_with("invalid_argument: ")
    );
    assert_eq!(server.home.events().len(), 6);
}

#[test]
fn a_screen_inside_a_batch_changes_the_view_of_the_next_steps() {
    let server = Server::fake("two_monitors", &[]);
    server.call("screen", json!({}));
    let answer = server.call(
        "batch",
        json!({"view": 1, "actions": [
            {"tool": "screen", "args": {"monitor": 1}},
            {"tool": "click", "args": {"x": 0, "y": 0}}
        ]}),
    );
    assert!(!answer.failed, "{}", answer.text);
    assert!(
        answer.text.ends_with("vista 2 · imagem 1024x768"),
        "{}",
        answer.text
    );
    assert_eq!(answer.image.unwrap().dimensions(), (1024, 768));
    assert_eq!(server.home.clicks(), ["-1023.5,0.5"]);

    let inner = json!({"actions": [{"tool": "click", "args": {"x": 1, "y": 1, "view": 2}}]});
    assert!(server.call("batch", inner).failed);
}

#[test]
fn a_failed_batch_keeps_the_view_it_told() {
    let server = Server::fake("", &[]);
    server.call("screen", json!({}));
    let answer = server.call(
        "batch",
        json!({"screen": false, "actions": [
            {"tool": "screen", "args": {"window": "deskgrip Fixture"}},
            {"tool": "click", "args": {"target": "button[name='Nenhum']"}}
        ]}),
    );
    assert!(
        answer.failed && answer.text.contains("1. screen: vista 2 · "),
        "{}",
        answer.text
    );
    // O centro de `Somar` na imagem da janela, que começa em 40,40.
    let click = server.call("click", quiet(SOMAR.0 - 40, SOMAR.1 - 40));
    assert!(!click.failed, "{}", click.text);
    assert_eq!(server.home.events(), ["fixture: click Somar left 1"]);
}

#[test]
fn a_cancelled_batch_gives_the_view_back_but_not_its_number() {
    let mut raw = Raw::initialized("");
    raw.call(1, "screen", json!({}));
    raw.read();
    raw.call(
        2,
        "batch",
        json!({"actions": [
            {"tool": "screen", "args": {"window": "deskgrip Fixture"}},
            {"tool": "click", "args": {"target": "button[name='Somar']"}},
            {"tool": "wait", "args": {"for": "ms", "ms": 20_000}}
        ]}),
    );
    while raw.home.clicks().is_empty() {
        std::thread::sleep(Duration::from_millis(10));
    }
    raw.send(&json!({
        "jsonrpc": "2.0",
        "method": "notifications/cancelled",
        "params": {"requestId": 2}
    }));
    // Quem cancelou não leu a resposta: os pixels dele são os da vista 1.
    raw.call(3, "click", quiet(SOMAR.0, SOMAR.1));
    assert_eq!(raw.read()["result"]["isError"], false);
    assert_eq!(raw.home.events(), ["fixture: click Somar left 1"; 2]);
    raw.call(4, "screen", json!({}));
    let answer = raw.read();
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("vista 3 · "), "{text}");
}

#[test]
fn a_stale_view_is_refused_without_clicking() {
    let server = Server::fake("", &[]);
    server.call("screen", json!({}));
    server.call("screen", json!({}));
    let stale = server.call("click", json!({"x": SOMAR.0, "y": SOMAR.1, "view": 1}));
    assert!(stale.failed && stale.image.is_none());
    assert!(
        stale
            .text
            .starts_with("invalid_argument: a vista atual é a 2"),
        "{}",
        stale.text
    );
    let outside = server.call("click", json!({"x": 1280, "y": 10}));
    assert!(outside.text.contains("1280x800"), "{}", outside.text);
    assert!(server.home.clicks().is_empty());
}

#[test]
fn a_hundred_clicks_arrive_in_the_order_they_were_sent() {
    let mut raw = Raw::initialized("");
    let turns = || TARGETS.iter().cycle().take(100);
    for (id, (_, x, y)) in (1..).zip(turns()) {
        raw.call(id, "click", quiet(*x, *y));
    }
    for _ in turns() {
        assert_eq!(raw.read()["result"]["isError"], false);
    }
    let expected: Vec<String> = turns()
        .map(|(name, _, _)| format!("fixture: click {name} left 1"))
        .collect();
    assert_eq!(raw.home.events(), expected);
}

#[test]
fn the_stop_file_blocks_everything_but_status() {
    let server = Server::fake("", &[]);
    for _ in 0..2 {
        assert!(server.home.run("stop").status.success());
        for tool in ["screen", "click"] {
            let args = if tool == "click" {
                click_somar()
            } else {
                json!({})
            };
            let answer = server.call(tool, args);
            assert!(
                answer.failed && answer.text.starts_with("stopped: "),
                "{}",
                answer.text
            );
        }
    }
    let status = server.call("status", json!({}));
    assert!(!status.failed && status.text.contains("deskgrip resume"));
    assert!(server.home.clicks().is_empty());

    assert!(server.home.run("resume").status.success());
    assert!(!server.call("click", click_somar()).failed);
}

#[test]
fn stop_and_cancel_reach_a_call_in_progress() {
    let slow_click = json!({"x": SOMAR.0, "y": SOMAR.1, "settle_ms": 20_000});
    let mut raw = Raw::initialized("");
    raw.call(1, "click", slow_click.clone());
    while raw.home.clicks().is_empty() {
        std::thread::sleep(Duration::from_millis(10));
    }
    raw.home.run("stop");
    let started = Instant::now();
    let answer = raw.read();
    assert!(started.elapsed() < Duration::from_secs(1));
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(text.starts_with("stopped: a ação já foi feita"), "{text}");
    raw.home.run("resume");

    raw.call(2, "click", slow_click);
    while raw.home.clicks().len() < 2 {
        std::thread::sleep(Duration::from_millis(10));
    }
    raw.send(&json!({
        "jsonrpc": "2.0",
        "method": "notifications/cancelled",
        "params": {"requestId": 2}
    }));
    let started = Instant::now();
    raw.call(3, "status", json!({}));
    assert_eq!(raw.read()["id"], 3);
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn closing_the_input_ends_the_process() {
    let mut raw = Raw::initialized("");
    raw.call(1, "status", json!({}));
    raw.read();
    assert!(raw.close().success());
}

#[test]
fn typed_text_never_reaches_the_log() {
    let secret = "olá, segredo da Ana";
    let server = Server::fake("", &[]);
    let answer = server.call(
        "batch",
        json!({"stop_on_error": false, "actions": [
            {"tool": "type", "args": {"text": secret}},
            {"tool": "element", "args": {"target": "text_field", "action": "set_value", "value": secret}},
            {"tool": "clipboard", "args": {"action": "set", "text": secret}}
        ]}),
    );
    assert!(!answer.text.is_empty());
    server.call("type", json!({"text": secret}));
    server.call("type", json!({"texto": secret}));
    let log = server.home.log();
    assert!(!log.contains("segredo"), "{log}");
    let lines: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["args"]["actions"][0]["args"]["text"]["chars"], 19);
    assert_eq!(lines[2]["result"], "invalid_argument");
}

#[test]
fn the_system_limits_come_back_with_their_code() {
    for (scenario, tool, code) in [
        ("prompt", "click", "blocked_by_system: "),
        ("locked", "click", "locked: "),
        ("locked", "screen", "locked: "),
        ("noperm", "click", "permission_denied: "),
        ("noperm", "screen", "permission_denied: "),
    ] {
        let server = Server::fake(scenario, &[]);
        let args = if tool == "click" {
            click_somar()
        } else {
            json!({})
        };
        let answer = server.call(tool, args);
        assert!(
            answer.failed && answer.text.starts_with(code),
            "{}",
            answer.text
        );
        assert!(!server.call("status", json!({})).failed);
        assert!(server.home.clicks().is_empty() && server.home.events().is_empty());
    }
    let server = Server::fake("prompt", &[]);
    assert!(!server.call("screen", json!({})).failed, "ver não age");
}

#[test]
fn the_cursor_is_drawn_where_the_pointer_really_is() {
    let server = Server::fake("drift", &[]);
    let image = server
        .call("click", json!({"x": 900, "y": 600}))
        .image
        .unwrap();
    assert!(magenta_near(&image, 910, 610) > 30);
    assert_eq!(*image.get_pixel(903, 609), *image.get_pixel(890, 590));
}

#[test]
fn pixels_land_on_the_desktop_in_every_scale() {
    // Cenário, monitor, maior lado, pixel clicado e onde ele cai no desktop.
    for (scenario, monitor, max_edge, size, pixel, desktop) in [
        ("", 0, 1568, (1280, 800), (100, 50), "100.5,50.5"),
        ("", 0, 640, (640, 400), (100, 50), "201.0,101.0"),
        ("scale2", 0, 4000, (2560, 1600), (201, 101), "100.8,50.8"),
        ("scale2", 0, 1568, (1568, 980), (0, 0), "0.4,0.4"),
        ("win150", 0, 1568, (1280, 800), (100, 50), "100.5,50.5"),
        (
            "two_monitors",
            1,
            1568,
            (1024, 768),
            (24, 10),
            "-999.5,10.5",
        ),
    ] {
        let server = Server::fake(scenario, &[]);
        let args = json!({"monitor": monitor, "max_edge": max_edge});
        let image = server.call("screen", args).image.unwrap();
        assert_eq!(image.dimensions(), size, "{scenario}");
        server.call("click", quiet(pixel.0, pixel.1));
        assert_eq!(server.home.clicks(), [desktop], "{scenario}");
    }
}

#[test]
fn doctor_exits_with_zero_only_when_everything_is_allowed() {
    let home = Home::new();
    let doctor = |scenarios: &str| {
        let output = home
            .deskgrip(Some(scenarios), &["doctor"])
            .output()
            .unwrap();
        (
            output.status.success(),
            String::from_utf8(output.stdout).unwrap(),
        )
    };
    let (ready, text) = doctor("");
    assert!(
        ready
            && text.contains("sessão: ")
            && text.contains("click: ok")
            && text.contains("windows: ok"),
        "{text}"
    );
    let (ready, text) = doctor("noperm");
    assert!(
        !ready && text.contains("Desktop simulado: falta; "),
        "{text}"
    );
    assert!(!doctor("locked").0);
    home.run("stop");
    let (ready, text) = doctor("");
    assert!(
        !ready && text.contains("retome com `deskgrip resume`"),
        "{text}"
    );
}
