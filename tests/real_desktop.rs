//! Janelas, aplicativos e área de transferência de verdade. Só roda com
//! `DESKGRIP_E2E=1`.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{Fixture, Server, require_a_test_machine};
use serde_json::json;

const TITLE: &str = "deskgrip Fixture";
/// Quanto a moldura e o arredondamento podem somar.
const SLACK: f64 = 2.0;

/// Uma linha de `windows` com `action: list`.
#[derive(Debug, Clone)]
struct Line {
    text: String,
    area: [f64; 4],
}

fn window(server: &Server) -> Option<Line> {
    let started = Instant::now();
    let list = server.call("windows", json!({"action": "list"}));
    println!("{} ms\n{}", started.elapsed().as_millis(), list.text);
    assert!(!list.failed && !list.text.contains("deskgrip cursor"));
    let text = list.text.lines().find(|line| line.contains(TITLE))?;
    let numbers = text.split_once(" · @").unwrap().1;
    let numbers = numbers.split(" · ").next().unwrap();
    let area: Vec<f64> = numbers
        .split([',', ' ', 'x'])
        .map(|number| number.parse().unwrap())
        .collect();
    Some(Line {
        text: text.to_owned(),
        area: area.try_into().unwrap(),
    })
}

/// O gerenciador de janelas atende depois: espera a lista mostrar o pedido.
fn wait_until(server: &Server, what: &str, is_done: impl Fn(&Line) -> bool) -> Line {
    let limit = Instant::now() + Duration::from_secs(10);
    loop {
        let line = window(server);
        if let Some(line) = line.clone().filter(&is_done) {
            return line;
        }
        assert!(Instant::now() < limit, "{what}: {line:?}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn act(server: &Server, args: serde_json::Value) {
    let mut args = args;
    args["window"] = json!(TITLE);
    let answer = server.call("windows", args);
    println!("{}", answer.text);
    assert!(!answer.failed, "{}", answer.text);
}

fn is_close(one: f64, other: f64) -> bool {
    (one - other).abs() <= SLACK
}

#[test]
#[ignore = "mexe em janelas; rode com DESKGRIP_E2E=1"]
fn the_seven_actions_change_the_window() {
    require_a_test_machine();
    let server = Server::real();
    let mut fixture = Fixture::open();

    act(&server, json!({"action": "move", "x": 100, "y": 80}));
    fixture.settle();
    let (before, inside) = (window(&server).unwrap().area, fixture.rect("Alvo C"));
    act(&server, json!({"action": "move", "x": 160, "y": 120}));
    wait_until(&server, "mover", |line| {
        is_close(line.area[0] - before[0], 60.0) && is_close(line.area[1] - before[1], 40.0)
    });
    fixture.settle();
    let moved = fixture.rect("Alvo C");
    assert!(
        is_close(moved[0] - inside[0], 60.0) && is_close(moved[1] - inside[1], 40.0),
        "a janela diz que foi de {inside:?} a {moved:?}"
    );

    act(
        &server,
        json!({"action": "resize", "width": 600, "height": 450}),
    );
    fixture.settle();
    let small = window(&server).unwrap().area;
    act(
        &server,
        json!({"action": "resize", "width": 700, "height": 500}),
    );
    let resized = wait_until(&server, "redimensionar", |line| {
        is_close(line.area[2] - small[2], 100.0) && is_close(line.area[3] - small[3], 50.0)
    });

    act(&server, json!({"action": "minimize"}));
    wait_until(&server, "minimizar", |line| {
        line.text.ends_with("minimizada")
    });
    act(&server, json!({"action": "restore"}));
    wait_until(&server, "restaurar", |line| {
        !line.text.ends_with("minimizada")
    });

    act(&server, json!({"action": "maximize"}));
    wait_until(&server, "maximizar", |line| {
        line.area[2] > 1000.0 && line.area[3] > 600.0
    });
    act(&server, json!({"action": "restore"}));
    wait_until(&server, "voltar do maximizado", |line| {
        is_close(line.area[2], resized.area[2]) && is_close(line.area[3], resized.area[3])
    });

    act(&server, json!({"action": "focus"}));
    wait_until(&server, "focar", |line| line.text.contains("em foco"));

    act(&server, json!({"action": "close"}));
    let limit = Instant::now() + Duration::from_secs(10);
    while window(&server).is_some() {
        assert!(Instant::now() < limit, "a janela não fechou");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// A janela de teste escreve muito na saída padrão: se ela herdasse a do servidor,
/// a próxima resposta já não seria lida.
#[test]
#[ignore = "abre e fecha programas; rode com DESKGRIP_E2E=1"]
fn opens_and_quits_a_program_by_path() {
    require_a_test_machine();
    let server = Server::real();
    let path = PathBuf::from(env!("CARGO_BIN_EXE_deskgrip"))
        .with_file_name(format!("fixture{}", std::env::consts::EXE_SUFFIX));
    let opened = server.call("apps", json!({"action": "open", "name": path}));
    println!("{}", opened.text);
    assert!(!opened.failed, "{}", opened.text);
    let pid = opened.text.split(['(', ')']).nth(1).unwrap().to_owned();
    let line = wait_until(&server, "abrir", |_| true);
    assert!(line.text.contains(&format!("({pid})")), "{line:?}");
    let list = server.call("apps", json!({"action": "list"}));
    println!("{}", list.text);
    assert!(list.text.contains(&format!("({pid})")));

    let quit = server.call("apps", json!({"action": "quit", "name": pid}));
    println!("{}", quit.text);
    assert!(!quit.failed && quit.text.contains(") encerrado"));
    assert!(window(&server).is_none());

    let missing = json!({"action": "open", "name": "programa-que-nao-existe"});
    let missing = server.call("apps", missing).text;
    assert!(missing.starts_with("not_found: "), "{missing}");
}

#[test]
#[cfg(not(target_os = "linux"))]
#[ignore = "abre e fecha programas; rode com DESKGRIP_E2E=1"]
fn opens_a_program_by_name() {
    require_a_test_machine();
    let server = Server::real();
    let name = if cfg!(windows) { "notepad" } else { "TextEdit" };
    let opened = server.call("apps", json!({"action": "open", "name": name}));
    println!("{}", opened.text);
    assert!(!opened.failed && opened.text.to_lowercase().contains(&name.to_lowercase()));
    // Pelo número: o nome pode mudar entre o atalho e o programa.
    let pid = opened.text.split(['(', ')']).nth(1).unwrap();
    std::thread::sleep(Duration::from_secs(3));
    let quit = server.call("apps", json!({"action": "quit", "name": pid}));
    println!("{}", quit.text);
    assert!(!quit.failed && quit.text.contains(") encerrado"));
}

#[test]
#[ignore = "troca a área de transferência; rode com DESKGRIP_E2E=1"]
fn another_process_reads_the_text_copied_here() {
    require_a_test_machine();
    let (one, other) = (Server::real(), Server::real_with(&["--no-overlay"], &[]));
    for text in ["olá, mundo ✓ 日本 😀\nsegunda linha", "x"] {
        let set = one.call("clipboard", json!({"action": "set", "text": text}));
        assert!(!set.failed, "{}", set.text);
        let read = other.call("clipboard", json!({"action": "get"}));
        println!("{}", read.text);
        assert_eq!(read.text.replace("\r\n", "\n"), text);
    }
}
