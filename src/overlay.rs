//! Janela do cursor e tecla de emergência. Por enquanto só o esqueleto: não há
//! janela, e o cursor vai desenhado na imagem.

use std::sync::mpsc::Receiver;

use crate::domain::view::Point;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CursorEvent {
    MoveTo(Point),
    Hide,
    Show,
    Quit,
}

/// Ocupa a thread principal até o servidor terminar.
pub fn run(events: &Receiver<CursorEvent>) {
    while let Ok(event) = events.recv() {
        if event == CursorEvent::Quit {
            return;
        }
    }
}

/// Se a pessoa vê o cursor na tela. Com `false`, ele é desenhado na imagem.
pub fn available() -> bool {
    false
}

/// Se já foi provado, neste sistema, que o clique atravessa a janela do cursor.
pub fn click_through() -> bool {
    false
}
