//! A janela do cursor e a tecla de emergência na tela de verdade. Um segundo
//! servidor, sem janela, é quem olha e quem clica. Só ele captura: no macOS, a
//! captura de dois processos do mesmo programa trava. Roda com `DESKGRIP_E2E=1`.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{Fixture, Server, Shown, magenta_near, require_a_test_machine};
use image::RgbImage;
use serde_json::{Value, json};

/// Do ponteiro a um ponto pintado da seta, e também do marcador.
const INSIDE: (u32, u32) = (5, 11);

fn open(options: &[&str], variables: &[(&str, &str)]) -> Server {
    require_a_test_machine();
    let server = Server::real_with(options, variables);
    let limit = Instant::now() + Duration::from_secs(60);
    loop {
        let status = server.call("status", json!({})).text;
        if status.contains("cursor na tela: sim") {
            println!("{status}");
            return server;
        }
        assert!(Instant::now() < limit, "{status}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn observer() -> Server {
    Server::real_with(&["--no-overlay"], &[])
}

fn act(server: &Server, tool: &str, mut args: Value) -> String {
    args["screen"] = json!(false);
    let answer = server.call(tool, args);
    println!("{}", answer.text);
    assert!(!answer.failed, "{tool}: {}", answer.text);
    answer.text
}

/// A tela sem nada desenhado por quem captura.
fn look(server: &Server) -> (RgbImage, Shown) {
    let screen = server.call("screen", json!({"cursor": false, "format": "png"}));
    assert!(!screen.failed, "{}", screen.text);
    (screen.image.unwrap(), Shown::read(&screen.text))
}

/// A tela com o cursor em `x` e `y`. A resposta de `move` não espera a janela
/// chegar, e quem olha aqui é outro processo.
fn look_for_the_cursor(server: &Server, x: u32, y: u32) -> RgbImage {
    let started = Instant::now();
    loop {
        let (screen, _) = look(server);
        let found = magenta_near(&screen, x, y);
        if found > 20 || started.elapsed() > Duration::from_secs(5) {
            println!("magenta: {found} em {} ms", started.elapsed().as_millis());
            screen
                .save(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cursor-na-tela.png"))
                .unwrap();
            assert!(found > 20, "o cursor não apareceu em {x},{y}");
            return screen;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "move o ponteiro; rode com DESKGRIP_E2E=1"]
fn the_arrow_is_on_the_screen_and_the_rest_of_the_window_is_not() {
    let (server, observer) = (open(&[], &[]), observer());
    let _fixture = Fixture::open();
    let (before, _) = look(&observer);
    let (x, y) = (before.width() / 2, before.height() / 2);
    assert_eq!(magenta_near(&before, x, y), 0);
    act(&server, "move", json!({"x": x, "y": y}));
    let after = look_for_the_cursor(&observer, x, y);
    // Por dentro e na borda da janela, que vai de 1 a 32 além do ponteiro.
    for (right, down) in [(28, 28), (28, 4), (20, 30), (32, 16), (16, 32), (24, 1)] {
        let at = (x + right, y + down);
        assert_eq!(
            before.get_pixel(at.0, at.1),
            after.get_pixel(at.0, at.1),
            "a janela cobre {at:?}, fora da seta"
        );
    }
}

#[test]
#[ignore = "move o ponteiro; rode com DESKGRIP_E2E=1"]
fn who_owns_the_window_sees_it_and_can_hide_it() {
    let server = open(&[], &[]);
    let (image, _) = look(&server);
    let (x, y) = (image.width() / 2, image.height() / 2);
    act(&server, "move", json!({"x": x, "y": y}));
    let own = server.call("screen", json!({"format": "png"}));
    let own = own.image.unwrap();
    assert!(magenta_near(&own, x, y) > 20);
    let (hidden, _) = look(&server);
    assert_eq!(magenta_near(&hidden, x, y), 0);
    let windows = server.call("windows", json!({"action": "list"})).text;
    assert!(!windows.contains("deskgrip cursor"), "{windows}");
}

#[test]
#[ignore = "clica; rode com DESKGRIP_E2E=1"]
fn clicks_go_through_the_window() {
    let (server, observer) = (open(&[], &[("DESKGRIP_OVERLAY_TRUST", "1")]), observer());
    let mut fixture = Fixture::open();
    let (_, shown) = look(&observer);
    let (x, y) = shown.pixel(fixture.rect("Alvo C"));

    // A janela fica parada em cima do alvo, e outro processo clica nela.
    let tip = json!({"x": x - INSIDE.0, "y": y - INSIDE.1});
    act(&server, "move", tip);
    look_for_the_cursor(&observer, x - INSIDE.0, y - INSIDE.1);
    act(&observer, "click", json!({"x": x, "y": y}));
    fixture.wait_for("fixture: click Alvo C left 1");

    let (x, y) = shown.pixel(fixture.rect("Alvo NO"));
    act(&server, "click", json!({"x": x, "y": y}));
    fixture.wait_for("fixture: click Alvo NO left 1");
}

#[test]
#[ignore = "clica e digita; rode com DESKGRIP_E2E=1"]
fn opening_and_moving_the_cursor_keep_the_focus_where_it_was() {
    let observer = observer();
    let mut fixture = Fixture::open();
    let (_, shown) = look(&observer);
    let (x, y) = shown.pixel(fixture.rect("Nome"));
    act(&observer, "click", json!({"x": x, "y": y}));
    // Quem ainda não atendeu o clique o põe onde o ponteiro já estiver.
    fixture.settle();
    let server = open(&[], &[]);
    act(&server, "move", json!({"x": 300, "y": 300}));
    act(&server, "type", json!({"text": "abc"}));
    fixture.wait_for("fixture: text abc");
}

#[test]
#[ignore = "aperta um atalho global; rode com DESKGRIP_E2E=1"]
fn the_emergency_key_stops_and_never_resumes() {
    let combo = "ctrl+alt+shift+f9";
    let (server, observer) = (open(&["--stop-key", combo], &[]), observer());
    let status = server.call("status", json!({})).text;
    assert!(
        status.contains(&format!("tecla de emergência: {combo}")),
        "{status}"
    );
    for _ in 0..2 {
        // No macOS o sistema entrega o atalho e some com a tecla: quem a enviou
        // responde que ela não chegou.
        let pressed = observer.call("key", json!({"combo": combo, "screen": false}));
        println!("{}", pressed.text);
        let limit = Instant::now() + Duration::from_secs(5);
        while !server.home.0.join("STOP").exists() {
            assert!(Instant::now() < limit, "a tecla não parou nada");
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(300));
        let refused = server.call("move", json!({"x": 300, "y": 300}));
        assert!(
            refused.failed && refused.text.starts_with("stopped: "),
            "{}",
            refused.text
        );
    }
}
