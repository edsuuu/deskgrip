//! O servidor por HTTP: quem entra, e dois clientes no mesmo desktop.

mod common;

use common::Web;
use serde_json::{Value, json};

fn list() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
}

/// O número da vista em `vista N · imagem …`.
fn view(text: &str) -> u64 {
    let number = text.strip_prefix("vista ").unwrap().split(' ').next();
    number.unwrap().parse().unwrap()
}

#[test]
fn only_the_key_from_this_computer_gets_in() {
    let web = Web::fake("");
    let key = Some(web.key.as_str());
    let code = |key, headers: &[(&str, &str)]| web.post(key, headers, &list()).0;

    assert_eq!(code(None, &[]), 401);
    assert_eq!(code(Some("errada"), &[]), 401);
    assert_eq!(code(Some(&web.key[1..]), &[]), 401);
    assert_eq!(code(key, &[("Host", "exemplo.com")]), 403);
    assert_eq!(code(key, &[("Origin", "https://exemplo.com")]), 403);
    let local = format!("http://localhost:{}", web.port);
    assert_eq!(code(key, &[("Origin", &local)]), 200);
    let (code, body) = web.post(key, &[], &list());
    assert!(code == 200 && body.contains("\"clipboard\""), "{body}");
}

#[test]
fn the_key_is_private_and_never_logged() {
    let web = Web::fake("");
    assert_eq!(web.key.len(), 64);
    assert!(!web.call("status", json!({})).1);
    assert!(!web.started.contains(&web.key), "{}", web.started);
    assert!(!web.home.log().contains(&web.key));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let file = std::fs::metadata(web.home.0.join("http.key")).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
    }
}

#[test]
fn a_click_only_works_on_the_view_of_who_sent_it() {
    let web = Web::fake("");
    let first = view(&web.call("screen", json!({})).0);
    let region = json!({"x": 0, "y": 0, "width": 200, "height": 200});
    let zoomed = web.call("screen", json!({"region": region, "view": first}));
    assert!(!zoomed.1, "{}", zoomed.0);
    let second = view(&zoomed.0);
    let before = web.home.events();

    for args in [
        json!({"x": 100, "y": 100, "view": first}),
        json!({"x": 100, "y": 100}),
    ] {
        let (text, failed) = web.call("click", args);
        assert!(failed && text.starts_with("invalid_argument: "), "{text}");
    }
    assert_eq!(
        web.home.events(),
        before,
        "a janela recebeu um clique recusado"
    );
    assert!(web.home.clicks().is_empty());

    let (text, failed) = web.call("click", json!({"x": 100, "y": 100, "view": second}));
    assert!(!failed, "{text}");
    assert_eq!(web.home.clicks().len(), 1);
}

#[test]
fn a_view_told_by_a_failed_batch_is_never_reused() {
    let web = Web::fake("");
    assert_eq!(view(&web.call("screen", json!({})).0), 1);
    let (text, failed) = web.call(
        "batch",
        json!({"view": 1, "screen": false, "actions": [
            {"tool": "screen", "args": {"window": "deskgrip Fixture"}},
            {"tool": "tree", "args": {"selector": "button"}},
            {"tool": "element", "args": {"target": "button[name='Nenhum']", "action": "press"}}
        ]}),
    );
    assert!(failed && text.contains("1. screen: vista 2 · "), "{text}");
    assert!(text.contains("3. element: not_found: "), "{text}");
    let before = web.home.events();

    // Os pixels da vista 1 venceram no lote, embora ele tenha falhado.
    let region = json!({"x": 600, "y": 400, "width": 300, "height": 300});
    let (text, failed) = web.call("screen", json!({"region": region, "view": 1}));
    assert!(failed && text.starts_with("invalid_argument: "), "{text}");
    let (text, failed) = web.call("screen", json!({"region": region, "view": 2}));
    assert!(!failed && view(&text) == 3, "{text}");

    let (text, failed) = web.call("click", json!({"x": 250, "y": 58, "view": 2}));
    assert!(failed && text.starts_with("invalid_argument: "), "{text}");
    assert_eq!(web.home.events(), before);
    assert!(web.home.clicks().is_empty());
}

#[test]
fn a_bad_address_or_a_busy_port_ends_with_a_clear_error() {
    let web = Web::fake("");
    let busy = format!("127.0.0.1:{}", web.port);
    for (address, reason) in [
        ("0.0.0.0:4321", "só atende neste computador"),
        (busy.as_str(), "a porta já está em uso"),
    ] {
        let output = web
            .home
            .deskgrip(Some(""), &["serve", "--http", address])
            .output()
            .unwrap();
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{error}");
        assert!(
            error.contains(reason) && !error.contains(&web.key),
            "{error}"
        );
    }
}
