//! O mesmo fio, contra a janela de teste. Move o ponteiro de verdade: só roda com
//! `DESKGRIP_E2E=1`, e o lugar dele são as máquinas do GitHub Actions.

mod common;

use common::{Fixture, Server, magenta_near};
use serde_json::json;

const NUMBERS: usize = 6;

/// Largura e altura da imagem, e o retângulo do desktop que ela mostra.
fn view(text: &str) -> [f64; NUMBERS] {
    let numbers: Vec<f64> = text
        .split_once("imagem ")
        .unwrap()
        .1
        .split(|character: char| !(character.is_ascii_digit() || "-.".contains(character)))
        .filter_map(|part| part.parse().ok())
        .collect();
    numbers.try_into().unwrap_or_else(|_| panic!("{text}"))
}

#[test]
#[ignore = "move o ponteiro; rode com DESKGRIP_E2E=1"]
fn sees_clicks_and_receives_the_new_screen() {
    assert_eq!(
        std::env::var("DESKGRIP_E2E").as_deref(),
        Ok("1"),
        "esta suíte move o ponteiro; rode com DESKGRIP_E2E=1"
    );
    let server = Server::real();
    println!("{}", server.call("status", json!({})).text);
    let mut fixture = Fixture::open();
    let button = fixture.rect("Somar");
    let targets = ["Alvo NO", "Alvo NE", "Alvo SO", "Alvo SE", "Alvo C"]
        .map(|name| (name, fixture.rect(name)));

    let screen = server.call("screen", json!({}));
    assert!(!screen.failed, "{}", screen.text);
    println!("{}", screen.text);
    let [width, height, left, top, area_width, area_height] = view(&screen.text);
    let image = screen.image.unwrap();
    assert_eq!(
        (f64::from(image.width()), f64::from(image.height())),
        (width, height)
    );
    let pixel = |[x, y, w, h]: [f64; 4]| {
        (
            ((x + w / 2.0 - left) * width / area_width) as u32,
            ((y + h / 2.0 - top) * height / area_height) as u32,
        )
    };

    let (x, y) = pixel(button);
    let click = server.call("click", json!({"x": x, "y": y, "view": 1}));
    println!("{}", click.text);
    assert!(!click.failed, "{}", click.text);
    fixture.wait_for("fixture: click Somar left 1");
    assert!(
        magenta_near(&click.image.unwrap(), x, y) > 30,
        "cursor no alvo"
    );

    for (name, rect) in targets {
        let (x, y) = pixel(rect);
        let click = server.call("click", json!({"x": x, "y": y, "screen": false}));
        assert!(!click.failed, "{name}: {}", click.text);
        fixture.wait_for(&format!("fixture: click {name} left 1"));
    }

    let step = json!({"tool": "click", "args": {"x": x, "y": y}});
    let batch = server.call("batch", json!({"actions": vec![step; 5]}));
    assert!(!batch.failed && batch.image.is_some(), "{}", batch.text);
}
