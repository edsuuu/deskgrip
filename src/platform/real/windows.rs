use std::rc::Rc;

use xa11y::AppExt;

use super::{rect, translate};
use crate::error::Error;
use crate::platform::{Rect, WindowInfo};

/// Uma janela aberta, com o que é preciso para ler e agir nela.
pub struct Open {
    pub info: WindowInfo,
    pub app: Rc<xa11y::App>,
    pub element: xa11y::Element,
}

pub fn list() -> Result<Vec<WindowInfo>, Error> {
    Ok(open()?.into_iter().map(|window| window.info).collect())
}

pub fn open() -> Result<Vec<Open>, Error> {
    let mut found = Vec::new();
    for app in xa11y::App::list().map_err(translate)? {
        // Um programa que não responde não esconde as janelas dos outros.
        let Ok(windows) = app.windows() else {
            continue;
        };
        let app = Rc::new(app);
        for (index, element) in windows.into_iter().enumerate() {
            let pid = app.pid.unwrap_or_default();
            let place = element.stable_id.clone().unwrap_or(index.to_string());
            found.push(Open {
                info: WindowInfo {
                    id: format!("{pid}:{place}"),
                    app: app.name.clone(),
                    pid,
                    title: element.name.clone().unwrap_or_default(),
                    bounds: element.bounds.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), rect),
                    focused: app.is_foreground() && element.states.active,
                    minimized: element.states.minimized == Some(true),
                },
                app: Rc::clone(&app),
                element,
            });
        }
    }
    Ok(found)
}

pub fn act() -> Result<(), Error> {
    Err(Error::not_implemented("agir numa janela"))
}
