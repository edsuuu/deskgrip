//! A árvore de acessibilidade. O texto indentado entra com a ferramenta `tree`.

use crate::domain::view::Rect;

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub role: String,
    pub name: String,
    pub value: String,
    /// `disabled`, `focused`, `checked`, `expanded`, `selected`, `offscreen`.
    pub states: Vec<String>,
    pub bounds: Option<Rect>,
    pub children: Vec<Node>,
}
