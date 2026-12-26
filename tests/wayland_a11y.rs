//! No Wayland, só a árvore e o elemento, sem mouse nem teclado: o executor não dá
//! `/dev/uinput`, e a permissão não se concede por script. Roda numa sessão do Sway
//! sem tela, no GitHub Actions, e é o único teste do Wayland.
#![cfg(target_os = "linux")]

mod common;

use std::process::Command;
use std::time::Duration;

use common::{Fixture, Server, require_a_test_machine};
use serde_json::{Value, json};

const TITLE: &str = "deskgrip Fixture";
/// A cor dos alvos da janela de teste.
const ORANGE: [u8; 3] = [214, 120, 40];

#[test]
#[ignore = "pede uma sessão Wayland; rode com DESKGRIP_E2E=1"]
fn reads_the_tree_and_presses_by_name() {
    require_a_test_machine();
    let server = Server::real();
    let status = server.call("status", json!({})).text;
    println!("{status}");
    assert!(status.contains("sessão: wayland"));
    let _fixture = Fixture::open();

    let tree = server.call("tree", json!({"window": TITLE}));
    println!("{}", tree.text);
    assert!(!tree.failed && tree.text.contains("\"Contagem: 0\""));
    let press = json!({
        "window": TITLE,
        "target": "button[name='Somar']",
        "action": "press",
        "screen": false
    });
    let press = server.call("element", press);
    println!("{}", press.text);
    assert!(!press.failed);
    std::thread::sleep(Duration::from_secs(1));
    let tree = server.call("tree", json!({"window": TITLE}));
    assert!(tree.text.contains("\"Contagem: 1\""), "{}", tree.text);
}

/// A verdade é do Sway (onde a janela está) e do `grim` (o que está desenhado ali).
/// O programa do Wayland conta os controles a partir da janela e o do XWayland, a
/// partir da tela: os dois têm de sair no mesmo lugar em que aparecem.
#[test]
#[ignore = "pede uma sessão do Sway com o XWayland e o grim; rode com DESKGRIP_E2E=1"]
fn says_where_each_control_is_on_the_screen() {
    require_a_test_machine();
    let server = Server::real();
    for open in [Fixture::open, Fixture::open_in_xwayland] {
        let _fixture = open();
        check_places(&server);
        run(
            "swaymsg",
            &[&format!(
                "[title=\"{TITLE}\"] floating enable, resize set 700 540, move position 300 100"
            )],
        );
        std::thread::sleep(Duration::from_secs(1));
        check_places(&server);
    }
}

/// O Sway põe as duas lado a lado, do mesmo tamanho: nada diz qual é qual.
#[test]
#[ignore = "pede uma sessão do Sway; rode com DESKGRIP_E2E=1"]
fn twin_windows_have_an_unknown_place() {
    require_a_test_machine();
    let server = Server::real();
    let mut fixture = Fixture::open_with_twins();
    let press = json!({
        "window": TITLE,
        "target": "button[name='Segunda janela']",
        "action": "press",
        "screen": false
    });
    let press = server.call("element", press);
    assert!(!press.failed, "{}", press.text);
    fixture.wait_for("fixture: window 2");
    std::thread::sleep(Duration::from_secs(1));

    let list = server.call("windows", json!({"action": "list"})).text;
    println!("{list}");
    let twins: Vec<&str> = list.lines().filter(|line| line.contains(TITLE)).collect();
    assert_eq!(twins.len(), 2, "{list}");
    let mut trees = String::new();
    for twin in twins {
        assert!(twin.contains(" · lugar desconhecido"), "{twin}");
        let id = twin.split(' ').next();
        let screen = server.call("screen", json!({"window": id})).text;
        println!("{screen}");
        assert!(
            screen.starts_with("unsupported: não pude determinar o lugar da janela"),
            "{screen}"
        );
        trees.push_str(&server.call("tree", json!({"window": id})).text);
    }
    println!("{trees}");
    assert!(
        trees.contains("button \"Somar\" lugar desconhecido"),
        "{trees}"
    );
}

fn check_places(server: &Server) {
    let tree = server.call("tree", json!({"window": TITLE})).text;
    println!("{tree}");
    assert!(tree.starts_with("vista 0 · imagem 1280x720\n"), "{tree}");
    let places: Vec<[i64; 4]> = tree.lines().filter_map(place).collect();
    let (window, controls) = places.split_first().unwrap();
    let sway: Value = serde_json::from_slice(&run("swaymsg", &["-t", "get_tree", "-r"])).unwrap();
    assert_eq!(Some(*window), window_in(&sway));

    let [left, top, width, height] = *window;
    assert!(controls.len() > 20, "{tree}");
    for control in controls {
        let [x, y, across, down] = *control;
        let is_inside =
            x >= left && y >= top && x + across <= left + width && y + down <= top + height;
        assert!(is_inside, "{control:?} fora de {window:?}");
    }

    let target = tree.lines().find(|line| line.contains("\"Alvo C\""));
    let [x, y, width, height] = target.and_then(place).unwrap();
    const AROUND: i64 = 6;
    let area = format!(
        "{},{} {}x{}",
        x - AROUND,
        y - AROUND,
        width + 2 * AROUND,
        height + 2 * AROUND
    );
    let shot = image::load_from_memory(&run("grim", &["-g", &area, "-"])).unwrap();
    let painted: Vec<(i64, i64)> = shot
        .to_rgb8()
        .enumerate_pixels()
        .filter(|(.., pixel)| pixel.0 == ORANGE)
        .map(|(x, y, _)| (i64::from(x), i64::from(y)))
        .collect();
    let first = |side: fn(&(i64, i64)) -> i64| painted.iter().map(side).min();
    assert_eq!(
        (first(|at| at.0), first(|at| at.1)),
        (Some(AROUND), Some(AROUND)),
        "o alvo não está pintado em {target:?}"
    );
}

/// Esquerda, topo, largura e altura de uma linha da árvore, como `@210,12 80x28`.
fn place(line: &str) -> Option<[i64; 4]> {
    let place = line.rsplit_once(" @")?.1;
    let numbers: Vec<i64> = place
        .split([',', ' ', 'x'])
        .map_while(|number| number.parse().ok())
        .collect();
    numbers.try_into().ok()
}

fn window_in(node: &Value) -> Option<[i64; 4]> {
    if node["name"] == TITLE {
        return Some(
            ["x", "y", "width", "height"].map(|side| node["rect"][side].as_i64().unwrap()),
        );
    }
    ["nodes", "floating_nodes"]
        .iter()
        .filter_map(|name| node[name].as_array())
        .flatten()
        .find_map(window_in)
}

fn run(program: &str, args: &[&str]) -> Vec<u8> {
    let output = Command::new(program).args(args).output().unwrap();
    assert!(output.status.success(), "{program}: {output:?}");
    output.stdout
}
