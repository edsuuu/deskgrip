use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use xa11y::{App, AppExt, Element, HiddenReason, Locator};

use super::windows::{self, Open};
use super::{place::Placer, translate};
use crate::error::{Code, Error};
#[cfg(not(windows))]
use crate::platform::AppInfo;
use crate::platform::{ElementAction, Found, Scope, find_app};

/// Onde procurar: uma janela, ou o aplicativo inteiro.
pub struct Place {
    pub app: Rc<App>,
    pub window: Option<Element>,
}

pub fn resolve(scope: &Scope) -> Result<Place, Error> {
    if let Some(wanted) = &scope.window {
        let Open { app, element, .. } = windows::find(scope.app.as_deref(), Some(wanted))?;
        return Ok(Place {
            app,
            window: Some(element),
        });
    }
    if let Some(name) = &scope.app {
        return Ok(Place {
            app: Rc::new(open_app(name)?),
            window: None,
        });
    }
    let app = match App::foreground(Duration::ZERO) {
        Ok(app) => app,
        Err(error) => {
            let Open { app, element, .. } =
                windows::find(None, None).map_err(|_| translate(error))?;
            return Ok(Place {
                app,
                window: Some(element),
            });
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

#[cfg(windows)]
fn open_app(wanted: &str) -> Result<App, Error> {
    let apps = super::apps::list()?;
    let pid = apps[find_app(&apps, wanted)?].pid;
    App::by_pid(pid, windows::ANSWER).map_err(translate)
}

#[cfg(not(windows))]
fn open_app(wanted: &str) -> Result<App, Error> {
    let mut apps = App::list().map_err(translate)?;
    let infos: Vec<AppInfo> = apps
        .iter()
        .map(|app| AppInfo {
            name: app.name.clone(),
            pid: app.pid.unwrap_or_default(),
            foreground: false,
        })
        .collect();
    Ok(apps.swap_remove(find_app(&infos, wanted)?))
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
    let placer = Placer::new();
    Ok(find(scope, selector)?
        .into_iter()
        .map(|element| Found {
            role: element.role.to_snake_case().to_owned(),
            name: element.name.clone().unwrap_or_default(),
            // Rolado para fora, o retângulo dele cai em cima de outro controle.
            bounds: (element.states.hidden_reason != Some(HiddenReason::ScrolledOut))
                .then(|| placer.bounds(&element, placer.spot(&element)))
                .flatten(),
            is_offscreen: !element.states.visible,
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
