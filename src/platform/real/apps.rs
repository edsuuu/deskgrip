use std::path::Path;
#[cfg(not(target_os = "linux"))]
use std::time::{Duration, Instant};

use super::windows;
use crate::error::{Code, Error};
use crate::platform::AppInfo;
#[cfg(not(target_os = "linux"))]
use crate::platform::find_app;

/// Quanto esperar um programa aberto pelo sistema aparecer na lista.
#[cfg(not(target_os = "linux"))]
const APPEAR: Duration = Duration::from_secs(5);
#[cfg(not(target_os = "linux"))]
const POLL: Duration = Duration::from_millis(100);

/// No Windows, os programas que têm janela.
#[cfg(windows)]
pub fn list() -> Result<Vec<AppInfo>, Error> {
    let mut apps: Vec<AppInfo> = Vec::new();
    for window in windows::list()? {
        match apps.iter_mut().find(|app| app.pid == window.pid) {
            Some(app) => app.foreground |= window.focused,
            None => apps.push(AppInfo {
                name: window.app,
                pid: window.pid,
                foreground: window.focused,
            }),
        }
    }
    Ok(apps)
}

#[cfg(not(windows))]
pub fn list() -> Result<Vec<AppInfo>, Error> {
    use xa11y::AppExt;

    let apps: Vec<AppInfo> = xa11y::App::list()
        .map_err(super::translate)?
        .into_iter()
        .filter_map(|app| {
            Some(AppInfo {
                name: app.name.clone(),
                pid: app.pid.filter(|pid| *pid != std::process::id())?,
                foreground: app.is_foreground(),
            })
        })
        .collect();
    #[cfg(target_os = "macos")]
    let apps = with_front(apps);
    Ok(apps)
}

/// Quando a acessibilidade não diz quem está na frente, vale a janela.
#[cfg(target_os = "macos")]
fn with_front(mut apps: Vec<AppInfo>) -> Vec<AppInfo> {
    if !apps.iter().any(|app| app.foreground) {
        let front = windows::front_window().map(|(pid, _)| pid);
        for app in &mut apps {
            app.foreground = Some(app.pid) == front;
        }
    }
    apps
}

/// O nome que o programa terá na lista.
fn stem(name_or_path: &str) -> String {
    Path::new(name_or_path)
        .file_stem()
        .map_or_else(|| name_or_path.into(), |stem| stem.to_string_lossy())
        .into_owned()
}

#[cfg(target_os = "linux")]
pub fn open(name_or_path: &str, args: &[String]) -> Result<AppInfo, Error> {
    // ponytail: caminho ou nome no PATH; ler os `.desktop` se alguém pedir pelo
    // nome que aparece no menu.
    spawn(name_or_path, args)
}

/// Um executável abre direto; nome e `.app`, pelo sistema.
#[cfg(target_os = "macos")]
pub fn open(name_or_path: &str, args: &[String]) -> Result<AppInfo, Error> {
    use std::process::Command;

    let path = Path::new(name_or_path);
    if path.is_absolute() && path.is_file() {
        return spawn(name_or_path, args);
    }
    let before = list()?;
    let mut command = Command::new("/usr/bin/open");
    command.args(["-a", name_or_path]);
    if !args.is_empty() {
        command.arg("--args").args(args);
    }
    let output = command
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| failed(name_or_path, &error))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(Error::new(
            Code::NotFound,
            format!("não consegui abrir `{name_or_path}`: {}", reason.trim()),
        ));
    }
    appeared(name_or_path, &before)
}

#[cfg(windows)]
pub fn open(name_or_path: &str, args: &[String]) -> Result<AppInfo, Error> {
    let before = list()?;
    let line: Vec<String> = args.iter().map(|argument| quote(argument)).collect();
    match super::win32::launch(name_or_path, &line.join(" "))? {
        Some(pid) => Ok(AppInfo {
            name: stem(name_or_path),
            pid,
            foreground: false,
        }),
        None => appeared(name_or_path, &before),
    }
}

/// O sistema abriu e não diz qual processo é: vale o de mesmo nome, ou o que não
/// estava na lista e já está na frente. Um processo novo atrás dos outros pode ser um
/// auxiliar do sistema: só vale no fim do prazo, e antes de quem já estava na frente.
#[cfg(not(target_os = "linux"))]
fn appeared(name_or_path: &str, before: &[AppInfo]) -> Result<AppInfo, Error> {
    let name = stem(name_or_path);
    let asked = Instant::now();
    loop {
        let mut apps = list()?;
        let is_new = |app: &AppInfo| !before.iter().any(|old| old.pid == app.pid);
        let late = asked.elapsed() > APPEAR;
        let index = find_app(&apps, &name)
            .ok()
            .or_else(|| apps.iter().position(|app| is_new(app) && app.foreground))
            .or_else(|| apps.iter().position(|app| late && is_new(app)))
            .or_else(|| apps.iter().position(|app| late && app.foreground));
        if let Some(index) = index {
            return Ok(apps.swap_remove(index));
        }
        if late {
            return Err(Error::new(
                Code::Timeout,
                format!("pedi para abrir `{name_or_path}`, e ele não apareceu na lista"),
            ));
        }
        std::thread::sleep(POLL);
    }
}

/// Com as três saídas descartadas: a saída padrão deste processo é o protocolo.
#[cfg(unix)]
fn spawn(program: &str, args: &[String]) -> Result<AppInfo, Error> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Um Ctrl+C no terminal do servidor não fecha o que ele abriu.
        .process_group(0)
        .spawn()
        .map_err(|error| failed(program, &error))?;
    let pid = child.id();
    // Sem ninguém esperando, o programa fechado continuaria na tabela de processos.
    std::thread::spawn(move || child.wait());
    Ok(AppInfo {
        name: stem(program),
        pid,
        foreground: false,
    })
}

#[cfg(unix)]
fn failed(program: &str, error: &std::io::Error) -> Error {
    let code = if error.kind() == std::io::ErrorKind::NotFound {
        Code::NotFound
    } else {
        Code::Platform
    };
    Error::new(code, format!("não consegui abrir `{program}`: {error}"))
}

/// O mesmo pedido de sair do menu do programa.
#[cfg(target_os = "macos")]
pub fn quit(app: &AppInfo) -> Result<(), Error> {
    use objc2_app_kit::NSRunningApplication;

    let asked = i32::try_from(app.pid)
        .ok()
        .and_then(NSRunningApplication::runningApplicationWithProcessIdentifier)
        .is_some_and(|running| running.terminate());
    if asked {
        return Ok(());
    }
    Err(Error::new(
        Code::Platform,
        format!("o macOS não entregou o pedido de sair a {}", app.name),
    ))
}

/// Fecha cada janela dele, como a pessoa faria.
#[cfg(not(target_os = "macos"))]
pub fn quit(app: &AppInfo) -> Result<(), Error> {
    if windows::close_all(app.pid)? {
        return Ok(());
    }
    Err(Error::new(
        Code::Unsupported,
        format!("{} não tem janela para fechar", app.name),
    ))
}

/// Um argumento na linha de comando do Windows, como `CommandLineToArgvW` a lê:
/// barra invertida só precisa dobrar antes de aspas.
#[cfg(any(windows, test))]
fn quote(argument: &str) -> String {
    let is_plain = |character: char| !character.is_whitespace() && character != '"';
    if !argument.is_empty() && argument.chars().all(is_plain) {
        return argument.to_owned();
    }
    let mut quoted = String::from('"');
    let mut slashes = 0;
    for character in argument.chars() {
        if character == '\\' {
            slashes += 1;
            continue;
        }
        let kept = if character == '"' {
            slashes * 2 + 1
        } else {
            slashes
        };
        quoted.push_str(&"\\".repeat(kept));
        quoted.push(character);
        slashes = 0;
    }
    quoted.push_str(&"\\".repeat(slashes * 2));
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_arguments_survive_spaces_quotes_and_slashes() {
        for (argument, line) in [
            ("simples", "simples"),
            (r"C:\pasta\a", r"C:\pasta\a"),
            ("", r#""""#),
            ("dois nomes", r#""dois nomes""#),
            (r#"a"b"#, r#""a\"b""#),
            (r"C:\duas palavras\", r#""C:\duas palavras\\""#),
            (r#"a\" b"#, r#""a\\\" b""#),
        ] {
            assert_eq!(quote(argument), line, "{argument}");
        }
    }

    #[test]
    fn the_name_comes_from_the_path() {
        assert_eq!(stem("/pasta/Editor de Texto.app"), "Editor de Texto");
        assert_eq!(stem("Safari"), "Safari");
    }
}
