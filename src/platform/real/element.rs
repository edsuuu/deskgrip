use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use xa11y::{App, AppExt, Element, HiddenReason, Locator};

use super::windows::{self, Open};
use super::{rect, translate};
use crate::error::{Code, Error};
use crate::platform::{ElementAction, Found, MAX_CANDIDATES, Scope, WindowInfo, find_window};

/// Onde procurar: uma janela, ou o aplicativo inteiro.
pub struct Place {
    pub app: Rc<App>,
    pub window: Option<Element>,
}

pub fn resolve(scope: &Scope) -> Result<Place, Error> {
    if let Some(wanted) = &scope.window {
        let mut open = windows::open()?;
        if let Some(app) = &scope.app {
            let app = app.to_lowercase();
            open.retain(|window| window.info.app.to_lowercase().contains(&app));
        }
        let infos: Vec<WindowInfo> = open.iter().map(|window| window.info.clone()).collect();
        let Open { app, element, .. } = open.swap_remove(find_window(&infos, wanted)?);
        return Ok(Place {
            app,
            window: Some(element),
        });
    }
    if let Some(name) = &scope.app {
        return Ok(Place {
            app: Rc::new(find_app(name)?),
            window: None,
        });
    }
    let app = match App::foreground(Duration::ZERO) {
        Ok(app) => app,
        Err(error) => {
            return windows::open()?
                .into_iter()
                .find(|window| window.info.focused)
                .map(|window| Place {
                    app: window.app,
                    window: Some(window.element),
                })
                .ok_or_else(|| translate(error));
        }
    };
    let mut windows = app.windows().map_err(translate)?;
    let active = windows.iter().position(|window| window.states.active);
    let window = if windows.is_empty() {
        None
    } else {
        Some(windows.swap_remove(active.unwrap_or(0)))
    };
    Ok(Place {
        app: Rc::new(app),
        window,
    })
}

/// O aplicativo com este nome; sem igual, com este trecho no nome.
fn find_app(wanted: &str) -> Result<App, Error> {
    let wanted = wanted.to_lowercase();
    let mut apps = App::list().map_err(translate)?;
    if apps.iter().any(|app| app.name.to_lowercase() == wanted) {
        apps.retain(|app| app.name.to_lowercase() == wanted);
    } else {
        apps.retain(|app| app.name.to_lowercase().contains(&wanted));
    }
    if apps.len() > 1 {
        let names: Vec<&str> = apps
            .iter()
            .take(MAX_CANDIDATES)
            .map(|app| app.name.as_str())
            .collect();
        return Err(Error::new(
            Code::Ambiguous,
            format!(
                "`{wanted}` serve a {} aplicativos: {}",
                apps.len(),
                names.join(", ")
            ),
        ));
    }
    apps.pop().ok_or_else(|| {
        Error::new(
            Code::NotFound,
            format!("não achei o aplicativo `{wanted}` aberto"),
        )
    })
}

pub fn find(scope: &Scope, selector: &str) -> Result<Vec<Element>, Error> {
    let place = resolve(scope)?;
    // A busca numa janela não a inclui: seletor que começa por ela parte do aplicativo.
    let names_a_window = ["window", "dialog"]
        .iter()
        .any(|role| selector.trim_start().starts_with(role));
    let locator = match &place.window {
        Some(window) if !names_a_window => Locator::new(
            Arc::clone(window.provider()),
            Some(window.data().clone()),
            selector,
        ),
        _ => place.app.locator(selector),
    };
    locator.elements().map_err(translate)
}

pub fn locate(scope: &Scope, selector: &str) -> Result<Vec<Found>, Error> {
    Ok(find(scope, selector)?
        .into_iter()
        .map(|element| Found {
            role: element.role.to_snake_case().to_owned(),
            name: element.name.clone().unwrap_or_default(),
            // Rolado para fora, o retângulo dele cai em cima de outro controle.
            bounds: element
                .bounds
                .filter(|_| element.states.hidden_reason != Some(HiddenReason::ScrolledOut))
                .map(rect),
        })
        .collect())
}

pub fn perform(scope: &Scope, selector: &str, action: ElementAction) -> Result<(), Error> {
    let mut found = find(scope, selector)?;
    if found.len() > 1 {
        return Err(Error::new(
            Code::Ambiguous,
            format!("`{selector}` serve a {} elementos", found.len()),
        ));
    }
    let element = found
        .pop()
        .ok_or_else(|| Error::new(Code::NotFound, format!("nenhum elemento em `{selector}`")))?;
    if !element.states.enabled && action != ElementAction::ScrollIntoView {
        return Err(Error::new(
            Code::Unsupported,
            format!("`{selector}` está desligado"),
        ));
    }
    match action {
        ElementAction::Press => element.press(),
        ElementAction::Focus => element.focus(),
        ElementAction::SetValue(value) => match (element.numeric_value, value.parse::<f64>()) {
            (Some(_), Ok(number)) => element.set_numeric_value(number),
            _ => element.set_value(&value),
        },
        ElementAction::Toggle => element.toggle(),
        ElementAction::Expand => element.expand(),
        ElementAction::Collapse => element.collapse(),
        ElementAction::Select => element.select(),
        ElementAction::ShowMenu => element.show_menu(),
        ElementAction::ScrollIntoView => element.scroll_into_view(),
    }
    .map_err(translate)
}
