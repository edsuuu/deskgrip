//! Ver e esperar, contra a janela de teste. Só roda com `DESKGRIP_E2E=1`.

mod common;

use std::time::{Duration, Instant};

use common::{Fixture, Server, Shown, require_a_test_machine};
use image::RgbImage;
use serde_json::{Value, json};
use xa11y::AppExt;

const TITLE: &str = "deskgrip Fixture";

/// Se o ponto tem o laranja dos alvos, com folga para o perfil de cor do monitor.
fn is_orange(image: &RgbImage, (x, y): (u32, u32)) -> bool {
    let [red, green, blue] = image.get_pixel(x, y).0;
    red > 160 && (70..190).contains(&green) && blue < 120
}

fn screen(server: &Server, args: Value) -> (Shown, RgbImage) {
    let screen = server.call("screen", args);
    assert!(!screen.failed, "{}", screen.text);
    println!("{}", screen.text);
    let (shown, image) = (Shown::read(&screen.text), screen.image.unwrap());
    assert_eq!(
        (f64::from(image.width()), f64::from(image.height())),
        (shown.width, shown.height)
    );
    (shown, image)
}

/// A primeira leitura das janelas demora 20 s no executor do Windows: mostra em quem.
fn print_how_long_each_app_takes() {
    let started = Instant::now();
    let apps = xa11y::App::list().unwrap();
    println!("lista de aplicativos: {:?}", started.elapsed());
    for app in apps {
        let started = Instant::now();
        let count = app.windows().map(|windows| windows.len());
        println!("{}: {count:?} janelas em {:?}", app.name, started.elapsed());
    }
}

#[test]
#[ignore = "captura a tela e clica; rode com DESKGRIP_E2E=1"]
fn monitor_scale_and_region_show_the_same_place() {
    require_a_test_machine();
    let server = Server::real();
    let mut fixture = Fixture::open();
    let target = fixture.rect("Alvo C");

    let (whole, image) = screen(
        &server,
        json!({"monitor": 0, "max_edge": 8192, "cursor": false}),
    );
    assert!(is_orange(&image, whole.pixel(target)), "tela inteira");
    let (half, image) = screen(
        &server,
        json!({"max_edge": (whole.width / 2.0) as u32, "format": "png", "cursor": false}),
    );
    let (x, y) = half.pixel(target);
    assert!(is_orange(&image, (x, y)), "metade");

    let region = json!({"x": x - 30, "y": y - 20, "width": 60, "height": 40});
    let (zoom, image) = screen(&server, json!({"region": region, "cursor": false}));
    assert!((zoom.width - 120.0).abs() <= 2.0, "aproximou: {zoom:?}");
    let (x, y) = zoom.pixel(target);
    assert!(is_orange(&image, (x, y)), "região");
    let click = server.call("click", json!({"x": x, "y": y, "view": 3}));
    assert!(!click.failed, "{}", click.text);
    fixture.wait_for("fixture: click Alvo C left 1");
}

#[test]
#[ignore = "captura a tela; rode com DESKGRIP_E2E=1"]
fn integrado_a_window_becomes_the_view() {
    require_a_test_machine();
    let server = Server::real();
    let fixture = Fixture::open();
    if cfg!(windows) {
        print_how_long_each_app_takes();
    }
    let (shown, image) = screen(&server, json!({"window": TITLE, "cursor": false}));
    for name in ["Alvo NO", "Alvo NE", "Alvo SO", "Alvo SE", "Alvo C"] {
        let (x, y) = shown.pixel(fixture.rect(name));
        assert!(is_orange(&image, (x, y)), "{name} em {x},{y}");
    }
}

#[test]
#[ignore = "clica; rode com DESKGRIP_E2E=1"]
fn wait_sees_the_screen_change_after_a_click() {
    require_a_test_machine();
    let server = Server::real();
    let mut fixture = Fixture::open();
    let (shown, _) = screen(&server, json!({}));
    let (x, y) = shown.pixel(fixture.rect("Mostrar depois"));
    assert!(!server.call("click", json!({"x": x, "y": y})).failed);
    let change = server.call("wait", json!({"for": "change"}));
    println!("{}", change.text);
    assert!(!change.failed && change.image.is_some(), "{}", change.text);
    fixture.wait_for("fixture: late");
    let stable = server.call("wait", json!({"for": "stable"}));
    assert!(!stable.failed, "{}", stable.text);
}

#[test]
#[ignore = "clica; rode com DESKGRIP_E2E=1"]
fn integrado_wait_finds_the_late_label() {
    require_a_test_machine();
    let server = Server::real();
    let mut fixture = Fixture::open();
    let (shown, _) = screen(&server, json!({}));
    let (x, y) = shown.pixel(fixture.rect("Mostrar depois"));
    let early = server.call(
        "wait",
        json!({"for": "text", "text": "Cheguei", "window": TITLE, "timeout_ms": 300}),
    );
    assert!(early.text.starts_with("timeout: "), "{}", early.text);

    let clicked = Instant::now();
    server.call("click", json!({"x": x, "y": y, "settle_ms": 0}));
    let late = json!({"for": "text", "text": "Cheguei", "window": TITLE, "timeout_ms": 15_000});
    let text = server.call("wait", late);
    println!("{}", text.text);
    assert!(!text.failed, "{}", text.text);
    assert!(clicked.elapsed() >= Duration::from_secs(1));
    fixture.wait_for("fixture: late");
    for (mode, failed) in [("element", false), ("gone", true)] {
        let answer = server.call(
            "wait",
            json!({
                "for": mode,
                "target": "static_text[name='Cheguei']",
                "window": TITLE,
                "timeout_ms": 1000
            }),
        );
        assert_eq!(answer.failed, failed, "{mode}: {}", answer.text);
    }
}
