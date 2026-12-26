//! A árvore e os elementos pelo nome, contra o desktop simulado.

mod common;

use common::Server;
use serde_json::json;

#[test]
fn the_tree_has_one_line_per_element_in_pixels_of_the_view() {
    let server = Server::fake("scale2", &[]);
    server.call("screen", json!({"max_edge": 640}));
    let tree = server.call("tree", json!({}));
    assert!(tree.image.is_none() && !tree.failed);
    let lines: Vec<&str> = tree.text.lines().collect();
    assert_eq!(lines[0], "vista 1 · imagem 640x400");
    assert_eq!(lines[1], "window \"deskgrip Fixture\" @20,20 320x240");
    for line in [
        "  static_text \"Contagem: 0\" @40,28 80x10",
        "  button \"Somar\" @125,26 40x14",
        "  button \"Desligado\" [disabled] @140,102 45x14",
        "  slider \"Volume\" = 0 @40,84 120x11",
        "  list_item \"Item 50\" [offscreen] fora da vista",
    ] {
        assert!(lines.contains(&line), "{line}\n{}", tree.text);
    }
    assert!(!tree.text.contains("corte"), "{}", tree.text);
}

#[test]
fn the_tree_says_what_it_cut_and_narrows_by_selector() {
    let server = Server::fake("", &[]);
    let short = server.call("tree", json!({"max_nodes": 5})).text;
    assert!(
        short.contains("corte: 5 elementos aqui e pelo menos 66 de fora"),
        "{short}"
    );
    assert_eq!(short.lines().count(), 7);
    let shallow = server.call("tree", json!({"depth": 0})).text;
    assert!(
        shallow.contains("corte: 1 elementos aqui e pelo menos 70 de fora"),
        "{shallow}"
    );

    let twins = server.call("tree", json!({"selector": "button[name='Duplicado']"}));
    assert_eq!(twins.text.lines().count(), 3, "{}", twins.text);
    let none = server.call("tree", json!({"selector": "button[name='Nenhum']"}));
    assert!(none.text.starts_with("not_found: "), "{}", none.text);
    let other = server.call("tree", json!({"app": "nenhum"}));
    assert!(other.text.starts_with("not_found: "), "{}", other.text);
}

#[test]
fn element_acts_without_the_pointer() {
    let server = Server::fake("", &[]);
    let act = |target: &str, action: &str, value: &str| {
        let mut args = json!({"target": target, "action": action});
        if !value.is_empty() {
            args["value"] = json!(value);
        }
        server.call("element", args)
    };
    let pressed = act("button[name='Somar']", "press", "");
    assert!(
        pressed
            .text
            .starts_with("press em button \"Somar\" · vista"),
        "{}",
        pressed.text
    );
    assert!(pressed.image.is_some());
    act("text_field", "set_value", "olá ✓ 日本");
    act("check_box", "toggle", "");
    act("slider", "set_value", "40");
    act("list_item[name='Item 30']", "scroll_into_view", "");
    assert_eq!(
        server.home.events(),
        [
            "fixture: click Somar left 1",
            "fixture: text olá ✓ 日本",
            "fixture: toggle Aceito true",
            "fixture: drag Volume 40",
            "fixture: scroll 30"
        ]
    );
    assert!(
        server.home.clicks().is_empty(),
        "o ponteiro não saiu do lugar"
    );
    let tree = server.call("tree", json!({})).text;
    for text in ["Contagem: 1", "= olá ✓ 日本", "\"Aceito\" [checked]"] {
        assert!(tree.contains(text), "{text}\n{tree}");
    }
}

#[test]
fn what_is_not_one_reachable_element_is_refused_without_acting() {
    let server = Server::fake("", &[]);
    let press = |target: &str| {
        server
            .call("element", json!({"target": target, "action": "press"}))
            .text
    };
    let twins = press("button[name='Duplicado']");
    assert!(
        twins.starts_with("ambiguous: ")
            && twins.contains("button \"Duplicado\" @80,204 90x28; button \"Duplicado\" @180,204"),
        "{twins}"
    );
    assert!(press("button[name='Nenhum']").starts_with("not_found: "));
    assert!(press("button[name='Desligado']").starts_with("unsupported: "));
    assert!(press("button[name=").starts_with("invalid_argument: "));

    // Uma vista que só mostra o canto da janela, sem o botão.
    server.call("screen", json!({}));
    let corner = json!({"region": {"x": 40, "y": 300, "width": 200, "height": 100}});
    assert!(!server.call("screen", corner).failed);
    for tool in ["click", "move"] {
        let hidden = server.call(tool, json!({"target": "button[name='Somar']"}));
        assert!(
            hidden.text.starts_with("not_found: ") && hidden.text.contains("fora da vista"),
            "{}",
            hidden.text
        );
    }
    let nowhere = server.call("click", json!({"target": "list_item[name='Item 50']"}));
    assert!(nowhere.failed, "{}", nowhere.text);
    assert!(server.home.events().is_empty() && server.home.clicks().is_empty());
}

#[test]
fn a_target_works_wherever_a_pixel_does() {
    let server = Server::fake("", &[]);
    let list = json!({"target": "list[name='Itens']", "dy": 3});
    let drag = json!({
        "from": {"target": "slider"},
        "to": {"target": "static_text[name='volume: 0']"},
        "app": "fixture"
    });
    for (tool, args) in [
        ("move", json!({"target": "button[name='Somar']"})),
        ("click", json!({"target": "button[name='Somar']"})),
        ("scroll", list),
        ("drag", drag),
    ] {
        let answer = server.call(tool, args);
        assert!(!answer.failed, "{tool}: {}", answer.text);
    }
    let events = server.home.events();
    assert_eq!(
        events[..2],
        ["fixture: click Somar left 1", "fixture: scroll 4"]
    );
    assert!(events.last().unwrap().starts_with("fixture: drag Volume "));
}

/// Como no Sway: de um programa que não diz onde está, só se sabe o que foi rolado.
#[test]
fn an_unknown_place_is_not_called_out_of_view() {
    let server = Server::fake("unplaced", &[]);
    let tree = server.call("tree", json!({})).text;
    for line in [
        "window \"deskgrip Fixture\" lugar desconhecido",
        "  button \"Somar\" lugar desconhecido",
        "  list_item \"Item 50\" [offscreen] fora da vista",
    ] {
        assert!(tree.lines().any(|other| other == line), "{line}\n{tree}");
    }

    let ambiguous = |target: &str| server.call("click", json!({"target": target})).text;
    let twins = ambiguous("button[name='Duplicado']");
    assert!(
        twins.contains("button \"Duplicado\" lugar desconhecido;"),
        "{twins}"
    );
    let scrolled = ambiguous("list_item[name^='Item 4']");
    assert!(scrolled.contains("\"Item 40\" fora da vista"), "{scrolled}");
}
