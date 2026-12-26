//! Ver e esperar, contra o desktop simulado.

mod common;

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use common::{Home, Raw, Server};
use deskgrip::dispatch::{Dispatcher, Options, Reply};
use deskgrip::log::Log;
use deskgrip::platform::fake::FakeDesktop;
use deskgrip::platform::{Desktop, ElementAction, Point, Scope, WindowAction};
use deskgrip::stop::Stop;
use serde_json::{Value, json};

const LATE_BUTTON: &str = "button[name='Mostrar depois']";

#[test]
fn every_monitor_uses_its_own_scale() {
    let server = Server::fake("scale2,two_monitors", &[]);
    for (args, text, size) in [
        (
            json!({"max_edge": 4000}),
            "vista 1 · imagem 2560x1600 = desktop 0,0 1280x800",
            (2560, 1600),
        ),
        (
            json!({"monitor": 1, "max_edge": 4000}),
            "vista 2 · imagem 1024x768 = desktop -1024,0 1024x768",
            (1024, 768),
        ),
        (
            json!({"monitor": 0, "max_edge": 640}),
            "vista 3 · imagem 640x400 = desktop 0,0 1280x800",
            (640, 400),
        ),
    ] {
        let screen = server.call("screen", args);
        assert_eq!(screen.text, text);
        assert_eq!(screen.image.unwrap().dimensions(), size);
    }
    let missing = server.call("screen", json!({"monitor": 2}));
    assert!(missing.text.starts_with("not_found: "), "{}", missing.text);
}

#[test]
fn a_region_zooms_into_the_last_image() {
    // Cenário, imagem inteira, região pedida, imagem dela e onde cai o primeiro pixel.
    for (scenario, whole, region, zoomed, first) in [
        ("", (640, 400), [100, 50, 80, 40], (160, 80), "200.5,100.5"),
        (
            "scale2",
            (640, 400),
            [100, 50, 80, 40],
            (320, 160),
            "200.2,100.2",
        ),
        (
            "win150",
            (640, 400),
            [600, 390, 90, 90],
            (80, 20),
            "1200.5,780.5",
        ),
    ] {
        let server = Server::fake(scenario, &[]);
        let screen = server.call("screen", json!({"max_edge": 640}));
        assert_eq!(screen.image.unwrap().dimensions(), whole);
        let [x, y, width, height] = region;
        let zoom = server.call(
            "screen",
            json!({"view": 1, "region": {"x": x, "y": y, "width": width, "height": height}}),
        );
        assert_eq!(
            zoom.image.expect(&zoom.text).dimensions(),
            zoomed,
            "{scenario}"
        );
        server.call("click", json!({"x": 0, "y": 0, "view": 2}));
        assert_eq!(server.home.clicks(), [first], "{scenario}");

        let stale = json!({"view": 1, "region": {"x": 0, "y": 0, "width": 9, "height": 9}});
        assert!(
            server
                .call("screen", stale)
                .text
                .contains("a vista atual é a 2")
        );
        let outside = json!({"region": {"x": 5000, "y": 0, "width": 9, "height": 9}});
        assert!(
            server
                .call("screen", outside)
                .text
                .starts_with("invalid_argument: ")
        );
    }
}

#[test]
fn a_window_becomes_the_view() {
    let server = Server::fake("scale2,two_monitors", &[]);
    let screen = server.call(
        "screen",
        json!({"window": "fixture", "format": "png", "max_edge": 4000}),
    );
    assert_eq!(
        screen.text,
        "vista 1 · imagem 1280x960 = desktop 40,40 640x480"
    );
    let image = screen.image.unwrap();
    // PNG não perde nada: a cor do botão `Somar` sai exata.
    assert_eq!(image.get_pixel(2 * 250, 2 * 20).0, [92, 107, 192]);
    let missing = server.call("screen", json!({"window": "Nenhuma"}));
    assert!(missing.text.starts_with("not_found: "), "{}", missing.text);
}

fn call(dispatcher: &mut Dispatcher, tool: &str, args: Value) -> Reply {
    dispatcher.call(tool, args.as_object().unwrap())
}

#[test]
fn a_covered_window_is_shown_as_it_is_with_a_warning() {
    let home = Home::new();
    let mut desktop = FakeDesktop::new("", Box::new(std::io::sink())).unwrap();
    let open = "button[name='Segunda janela']";
    desktop
        .perform(&Scope::default(), open, ElementAction::Press)
        .unwrap();
    desktop
        .window("Fixture 2", WindowAction::Move(Point { x: 60.0, y: 60.0 }))
        .unwrap();
    let (cursor, _events) = channel();
    let mut dispatcher = Dispatcher::new(
        Box::new(desktop),
        Stop::new(&home.0),
        Log::new(home.0.join("actions.jsonl"), false),
        Options::default(),
        cursor,
    );

    let covered = call(
        &mut dispatcher,
        "screen",
        json!({"window": "deskgrip Fixture"}),
    );
    assert!(covered.image.is_some());
    assert!(
        covered.text.starts_with("vista 1 · imagem 640x480")
            && covered.text.contains("coberta por \"Fixture 2\""),
        "{}",
        covered.text
    );
    // Olhar não trouxe a janela para a frente.
    let front = call(&mut dispatcher, "tree", json!({})).text;
    assert!(front.contains("window \"Fixture 2\""), "{front}");
    let focused = call(&mut dispatcher, "screen", json!({"window": "Fixture 2"}));
    assert!(!focused.text.contains("aviso"), "{}", focused.text);
    let both = call(&mut dispatcher, "screen", json!({"window": "fix"}));
    assert!(
        both.text.starts_with("ambiguous: ") && both.text.contains("2 \"Fixture 2\""),
        "{}",
        both.text
    );
}

#[test]
fn wait_never_returns_before_the_late_label() {
    for args in [
        json!({"for": "text", "text": "cheguei"}),
        json!({"for": "element", "target": "static_text[name='Cheguei']"}),
        json!({"for": "change"}),
    ] {
        let server = Server::fake("", &[]);
        let clicked = Instant::now();
        assert!(
            !server
                .call("click", json!({"target": LATE_BUTTON, "settle_ms": 0}))
                .failed
        );
        let answer = server.call("wait", args.clone());
        assert!(!answer.failed, "{args}: {}", answer.text);
        assert!(clicked.elapsed() >= Duration::from_secs(1), "{args}");
        assert!(clicked.elapsed() < Duration::from_secs(4), "{args}");
        assert!(
            answer.text.contains("vista 0 · imagem 1280x800"),
            "{}",
            answer.text
        );
        assert_eq!(server.home.events(), ["fixture: late"], "{args}");
        // O rótulo está na imagem que voltou.
        let image = answer.image.unwrap();
        assert!(image.get_pixel(385, 141)[0] < 130, "{args}");
    }
}

#[test]
fn wait_gives_up_at_the_deadline() {
    let server = Server::fake("", &[]);
    server.call("screen", json!({}));
    for mut args in [
        json!({"for": "text", "text": "nunca"}),
        json!({"for": "element", "target": "button[name='Nenhum']"}),
        json!({"for": "gone", "target": "button[name='Somar']"}),
        json!({"for": "change"}),
    ] {
        args["timeout_ms"] = json!(300);
        let started = Instant::now();
        let answer = server.call("wait", args.clone());
        assert!(
            answer.failed && answer.text.starts_with("timeout: "),
            "{args}: {}",
            answer.text
        );
        let took = started.elapsed().as_millis();
        assert!((300..1500).contains(&took), "{args}: {took} ms");
    }
    let broken = server.call("wait", json!({"for": "element", "target": "button["}));
    assert!(
        broken.text.starts_with("invalid_argument: "),
        "{}",
        broken.text
    );
}

#[test]
fn wait_for_what_already_happened_returns_at_once() {
    let server = Server::fake("", &[]);
    let started = Instant::now();
    for args in [
        json!({"for": "stable"}),
        json!({"for": "gone", "target": "button[name='Nenhum']"}),
        json!({"for": "gone", "target": "button", "app": "fechado"}),
        json!({"for": "ms", "ms": 50}),
    ] {
        let answer = server.call("wait", args.clone());
        assert!(!answer.failed && answer.image.is_some(), "{}", answer.text);
    }
    assert!(started.elapsed() < Duration::from_secs(4));

    // A tela mudou depois da imagem que o cliente tem, antes de ele pedir para esperar.
    let late = json!({"target": LATE_BUTTON});
    server.call("click", late);
    std::thread::sleep(Duration::from_millis(1100));
    let started = Instant::now();
    assert!(!server.call("wait", json!({"for": "change"})).failed);
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn the_stop_reaches_a_wait() {
    for args in [
        json!({"for": "ms", "ms": 60_000}),
        json!({"for": "text", "text": "nunca", "timeout_ms": 60_000}),
    ] {
        let mut raw = Raw::initialized("");
        raw.call(1, "wait", args);
        std::thread::sleep(Duration::from_millis(300));
        let started = Instant::now();
        raw.home.run("stop");
        let answer = raw.read();
        let text = answer["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("stopped: "), "{text}");
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
