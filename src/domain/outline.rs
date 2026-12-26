//! A árvore de acessibilidade em texto indentado, com retângulos em pixels da vista.

use crate::domain::view::{Rect, View};

/// Nome e valor maiores que isto são cortados, em caracteres.
const MAX_TEXT: usize = 200;
pub const UNKNOWN_PLACE: &str = "lugar desconhecido";

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub role: String,
    pub name: String,
    pub value: String,
    /// `disabled`, `focused`, `checked`, `expanded`, `selected`, `offscreen`.
    pub states: Vec<String>,
    pub bounds: Option<Rect>,
    /// Quantos elementos ficaram de fora aqui; `Some(0)` quando o ramo não foi lido.
    pub cut: Option<usize>,
    pub children: Vec<Node>,
}

/// O retângulo na vista, ou o aviso de que ele não aparece nela. Sem retângulo, só
/// está fora com certeza o que o programa diz que não mostra.
pub fn place(bounds: Option<Rect>, is_offscreen: bool, view: &View) -> String {
    if bounds.is_none() && !is_offscreen {
        return UNKNOWN_PLACE.to_owned();
    }
    bounds
        .and_then(|bounds| view.rect_to_image(bounds))
        .map_or_else(
            || "fora da vista".to_owned(),
            |area| {
                format!(
                    "@{:.0},{:.0} {:.0}x{:.0}",
                    area.x, area.y, area.width, area.height
                )
            },
        )
}

/// Uma linha por elemento: `papel "nome" = valor [estados] @x,y LxA`.
pub fn write(nodes: &[Node], view: &View) -> String {
    let mut lines = Vec::new();
    let mut cut = Vec::new();
    for node in nodes {
        write_node(node, view, 0, &mut lines, &mut cut);
    }
    if !cut.is_empty() {
        lines.push(format!(
            "corte: {} elementos aqui e pelo menos {} de fora, nos ramos com …; \
             aumente `depth` ou `max_nodes`, ou aponte `window` ou `selector`",
            lines.len(),
            cut.iter().sum::<usize>()
        ));
    }
    lines.join("\n")
}

fn write_node(
    node: &Node,
    view: &View,
    depth: usize,
    lines: &mut Vec<String>,
    cut: &mut Vec<usize>,
) {
    let mut line = format!(
        "{}{} \"{}\"",
        "  ".repeat(depth),
        node.role,
        one_line(&node.name)
    );
    if !node.value.is_empty() {
        line.push_str(&format!(" = {}", one_line(&node.value)));
    }
    if !node.states.is_empty() {
        line.push_str(&format!(" [{}]", node.states.join(", ")));
    }
    let is_offscreen = node.states.iter().any(|state| state == "offscreen");
    line.push_str(&format!(" {}", place(node.bounds, is_offscreen, view)));
    if let Some(left_out) = node.cut {
        line.push_str(" …");
        cut.push(left_out);
    }
    lines.push(line);
    for child in &node.children {
        write_node(child, view, depth + 1, lines, cut);
    }
}

fn one_line(text: &str) -> String {
    let total = text.chars().count();
    let mut line: String = text
        .chars()
        .take(MAX_TEXT)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    if total > MAX_TEXT {
        line.push_str(&format!("… (+{})", total - MAX_TEXT));
    }
    line
}

/// Se algum nome ou valor da árvore tem o trecho, sem diferenciar maiúsculas.
pub fn contains(nodes: &[Node], lower: &str) -> bool {
    nodes.iter().any(|node| {
        node.name.to_lowercase().contains(lower)
            || node.value.to_lowercase().contains(lower)
            || contains(&node.children, lower)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(role: &str, name: &str, bounds: Option<Rect>) -> Node {
        Node {
            role: role.to_owned(),
            name: name.to_owned(),
            value: String::new(),
            states: vec![],
            bounds,
            cut: None,
            children: vec![],
        }
    }

    #[test]
    fn writes_one_line_per_element_in_pixels_of_the_view() {
        let view = View::fit(Rect::new(100.0, 0.0, 400.0, 200.0), 2.0, 400);
        let mut window = node("window", "Notas", Some(Rect::new(100.0, 0.0, 400.0, 200.0)));
        window.children = vec![
            Node {
                value: "duas\nlinhas".to_owned(),
                states: vec!["focused".to_owned(), "expanded".to_owned()],
                ..node(
                    "text_field",
                    "Corpo",
                    Some(Rect::new(120.0, 10.0, 50.0, 20.0)),
                )
            },
            node("button", "Longe", Some(Rect::new(900.0, 0.0, 10.0, 10.0))),
            node("button", "Sem lugar", None),
        ];
        assert_eq!(
            write(&[window], &view),
            "window \"Notas\" @0,0 400x200\n  \
             text_field \"Corpo\" = duas linhas [focused, expanded] @20,10 50x20\n  \
             button \"Longe\" fora da vista\n  \
             button \"Sem lugar\" lugar desconhecido"
        );
    }

    #[test]
    fn says_what_was_left_out() {
        let view = View::fit(Rect::new(0.0, 0.0, 100.0, 100.0), 1.0, 100);
        let text = write(
            &[Node {
                cut: Some(7),
                ..node("list", &"a".repeat(MAX_TEXT + 5), None)
            }],
            &view,
        );
        assert!(text.contains("a… (+5)\" lugar desconhecido …\n"), "{text}");
        assert!(
            text.contains("corte: 1 elementos aqui e pelo menos 7 de fora"),
            "{text}"
        );
    }

    #[test]
    fn finds_text_in_names_and_values_at_any_depth() {
        let mut window = node("window", "Notas", None);
        window.children = vec![Node {
            value: "Olá, MUNDO".to_owned(),
            ..node("text_field", "Corpo", None)
        }];
        let nodes = [window];
        assert!(contains(&nodes, "olá, mundo") && contains(&nodes, "corpo"));
        assert!(!contains(&nodes, "ausente"));
    }
}
