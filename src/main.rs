use std::process::ExitCode;
use std::sync::mpsc;

use deskgrip::dispatch::{Dispatcher, Options};
use deskgrip::domain::keys;
use deskgrip::error::{Code, Error};
use deskgrip::http::{self, Http};
use deskgrip::log::Log;
use deskgrip::mcp::{self, Server};
use deskgrip::platform::{self, Desktop, Display};
use deskgrip::stop::Stop;
use deskgrip::{overlay, state, tools};

const HELP: &str = "\
deskgrip: servidor MCP que deixa qualquer IA ver e operar o computador

  deskgrip [serve]    atende um cliente MCP pela entrada e saída padrão
  deskgrip doctor     mostra a sessão, as permissões e o que falta; sai com 0 se tudo estiver liberado
  deskgrip stop       parada de emergência: para todos os servidores abertos
  deskgrip resume     retoma depois da parada
  deskgrip key        mostra a chave do HTTP
  deskgrip --version

Opções de serve:
  --http 127.0.0.1:PORTA   atende por HTTP em vez da entrada padrão, só neste
                           computador e com chave (use uma porta de 4320 a 4329)
  --read-only              só ver: as ferramentas que agem somem da lista
  --no-overlay             sem a janela do cursor e sem a tecla de emergência
  --stop-key COMBO         tecla de emergência (ctrl+alt+shift+escape)
  --max-edge N             maior lado da imagem, em pixels (1568)
  --settle-ms N            espera entre a ação e a imagem (300)
  --cursor-ms N            tempo do cursor até o alvo (120)
  --log-text               grava no registro os textos digitados
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    run(&args).unwrap_or_else(|error| {
        eprintln!("deskgrip: {error}");
        ExitCode::FAILURE
    })
}

fn run(args: &[String]) -> Result<ExitCode, Error> {
    let (command, rest) = match args.split_first() {
        Some((first, rest)) if !first.starts_with("--") => (first.as_str(), rest),
        Some((first, [])) if matches!(first.as_str(), "--version" | "--help") => {
            (first.as_str(), &[][..])
        }
        _ => ("serve", args),
    };
    if command == "serve" {
        return serve(&Settings::parse(rest)?);
    }
    if let Some(extra) = rest.first() {
        return Err(Error::invalid(format!("`{command}` não aceita `{extra}`")));
    }
    match command {
        "--version" => println!("deskgrip {}", env!("CARGO_PKG_VERSION")),
        "--help" => print!("{HELP}"),
        "doctor" => return doctor(),
        "stop" => {
            Stop::new(&state::home()?).trigger()?;
            println!("parado; retome com `deskgrip resume`");
        }
        "resume" => {
            Stop::new(&state::home()?).resume()?;
            println!("retomado");
        }
        "key" => println!("{}", http::key(&state::home()?)?),
        _ => {
            return Err(Error::invalid(format!(
                "comando `{command}` não existe; veja `deskgrip --help`"
            )));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn doctor() -> Result<ExitCode, Error> {
    let home = state::home()?;
    let mut desktop = platform::open(&home)?;
    let (report, ready) = tools::status::report(desktop.as_mut(), Stop::new(&home).is_set());
    println!("{report}");
    Ok(if ready {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn serve(settings: &Settings) -> Result<ExitCode, Error> {
    #[cfg(feature = "overlay")]
    if let Some(path) = std::env::var_os("DESKGRIP_OVERLAY_SHOT") {
        return Err(Error::new(Code::Platform, overlay::shoot(path.into())));
    }
    let home = state::home()?;
    // Antes de tudo: endereço de fora ou porta ocupada nem abre o desktop.
    let http = settings
        .http
        .as_deref()
        .map(|address| Http::open(address, &home))
        .transpose()?;
    let mut desktop = platform::open(&home)?;
    let stop = Stop::new(&home);
    if stop.is_set() {
        eprintln!("deskgrip: parada de emergência ativa; retome com `deskgrip resume`");
    }
    let mut options = settings.options.clone();
    options.require_view = http.is_some();
    let cursor = cursor(settings, desktop.as_mut(), &stop);
    let log = Log::new(home.join("actions.jsonl"), settings.log_text);
    let (jobs, queue) = mpsc::channel();
    let server = Server {
        jobs,
        read_only: options.read_only,
    };
    let dispatcher = Dispatcher::new(desktop, stop, log, options);
    let worker = std::thread::spawn(move || dispatcher.run(queue));
    let server = std::thread::spawn(move || {
        let served = match http {
            Some(http) => http.serve(server),
            None => mcp::serve_stdio(server),
        };
        overlay::quit();
        served
    });
    overlay::run(cursor);
    let crashed = |_| Error::new(Code::Platform, "o servidor caiu");
    let served = server.join().map_err(crashed)?;
    worker.join().map_err(crashed)?;
    served.map(|()| ExitCode::SUCCESS)
}

/// O que a janela do cursor precisa, ou por que ela não abre.
fn cursor(
    settings: &Settings,
    desktop: &mut dyn Desktop,
    stop: &Stop,
) -> Result<overlay::Setup, String> {
    if settings.no_overlay {
        return Err("desligado com --no-overlay".to_owned());
    }
    if std::env::var("DESKGRIP_PLATFORM").is_ok_and(|platform| platform == "fake") {
        return Err("o desktop é simulado".to_owned());
    }
    match desktop.session().display {
        Display::None => return Err("esta sessão não tem tela".to_owned()),
        Display::Wayland => {
            return Err(
                "o Wayland não deixa pôr janela em cima das outras nem atalho global".to_owned(),
            );
        }
        _ => {}
    }
    let monitors = desktop.monitors().map_err(|error| error.to_string())?;
    Ok(overlay::Setup {
        stop: stop.clone(),
        stop_key: settings.options.stop_key.clone(),
        cursor_ms: settings.options.cursor_ms,
        capture_scale: monitors
            .first()
            .map_or(1.0, |monitor| monitor.capture_scale),
    })
}

#[derive(Debug, Default)]
struct Settings {
    options: Options,
    http: Option<String>,
    log_text: bool,
    no_overlay: bool,
}

impl Settings {
    fn parse(args: &[String]) -> Result<Self, Error> {
        let mut settings = Self::default();
        let mut args = args.iter();
        while let Some(option) = args.next() {
            let mut value = || {
                args.next()
                    .ok_or_else(|| Error::invalid(format!("falta o valor de {option}")))
            };
            match option.as_str() {
                "--http" => settings.http = Some(value()?.clone()),
                "--read-only" => settings.options.read_only = true,
                "--no-overlay" => settings.no_overlay = true,
                "--stop-key" => settings.options.stop_key = keys::stop_chord(value()?)?,
                "--max-edge" => {
                    settings.options.max_edge = number(option, value()?, 64..=8192)? as u32;
                }
                "--settle-ms" => {
                    settings.options.settle_ms = number(option, value()?, 0..=30_000)?;
                }
                "--cursor-ms" => {
                    settings.options.cursor_ms = number(option, value()?, 0..=5_000)?;
                }
                "--log-text" => settings.log_text = true,
                _ => {
                    return Err(Error::invalid(format!(
                        "opção `{option}` não existe; veja `deskgrip --help`"
                    )));
                }
            }
        }
        Ok(settings)
    }
}

fn number(option: &str, value: &str, range: std::ops::RangeInclusive<u64>) -> Result<u64, Error> {
    value
        .parse()
        .ok()
        .filter(|number| range.contains(number))
        .ok_or_else(|| {
            Error::invalid(format!(
                "{option} vai de {} a {}, veio `{value}`",
                range.start(),
                range.end()
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Settings, Error> {
        let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        Settings::parse(&args)
    }

    #[test]
    fn reads_the_options_of_serve() {
        let settings = parse("--read-only --max-edge 900 --settle-ms 0 --log-text").unwrap();
        assert!(settings.options.read_only && settings.log_text);
        assert_eq!(
            (settings.options.max_edge, settings.options.settle_ms),
            (900, 0)
        );
        assert_eq!(parse("").unwrap().options.max_edge, 1568);
        let settings = parse("--no-overlay --stop-key Ctrl+Alt+F9").unwrap();
        assert!(settings.no_overlay);
        assert_eq!(settings.options.stop_key.to_string(), "ctrl+alt+f9");
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for line in [
            "--read-onli",
            "--max-edge",
            "--max-edge 0",
            "--settle-ms -1",
            "--stop-key a",
        ] {
            assert_eq!(
                parse(line).unwrap_err().code,
                Code::InvalidArgument,
                "{line}"
            );
        }
    }
}
