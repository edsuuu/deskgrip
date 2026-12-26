//! No Wayland, só a árvore e o elemento, sem mouse nem teclado: o executor não dá
//! `/dev/uinput`, e a permissão não se concede por script. Roda numa sessão do Sway
//! sem tela, no GitHub Actions, e é o único teste do Wayland.
#![cfg(target_os = "linux")]

mod common;

use common::{Fixture, Server, require_a_test_machine};
use serde_json::json;

const TITLE: &str = "deskgrip Fixture";

#[test]
#[ignore = "pede uma sessão Wayland; rode com DESKGRIP_E2E=1"]
fn reads_the_tree_and_presses_by_name() {
    require_a_test_machine();
    let server = Server::real();
    let status = server.call("status", json!({})).text;
    println!("{status}");
    assert!(status.contains("sessão: wayland"));
    let _fixture = Fixture::open();

    let since = std::time::Instant::now();
    for _ in 0..15 {
        println!("DIAG {:?}", since.elapsed());
        println!(
            "DIAG windows {}",
            server.call("windows", json!({"action": "list"})).text
        );
        println!(
            "DIAG apps {}",
            server.call("apps", json!({"action": "list"})).text
        );
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    let sway = std::process::Command::new("swaymsg")
        .args(["-t", "get_tree"])
        .output()
        .unwrap();
    println!("DIAG sway {}", String::from_utf8_lossy(&sway.stdout));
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
    std::thread::sleep(std::time::Duration::from_secs(1));
    let tree = server.call("tree", json!({"window": TITLE}));
    assert!(tree.text.contains("\"Contagem: 1\""), "{}", tree.text);
}
