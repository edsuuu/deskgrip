use std::process::ExitCode;
use std::sync::mpsc;

use deskgrip::dispatch::{Dispatcher, Options};
use deskgrip::error::{Code, Error};
use deskgrip::log::Log;
use deskgrip::overlay::{self, CursorEvent};
use deskgrip::stop::Stop;
use deskgrip::{http, mcp, platform, state, tools};

const HELP: &str = "\
deskgrip: servidor MCP que deixa qualquer IA ver e operar o computador

  deskgrip [serve]    atende um cliente MCP pela entrada e saída padrão
  deskgrip doctor     mostra a sessão, as permissões e o que falta; sai com 0 se tudo estiver liberado
  deskgrip stop       parada de emergência: para todos os servidores abertos
  deskgrip resume     retoma depois da parada
  deskgrip key        mostra a chave do HTTP
  deskgrip --version

Opções de serve:
  --http 127.0.0.1:PORTA   atende por HTTP local, com chave
  --read-only              só ver: as ferramentas que agem somem da lista
  --no-overlay             sem a janela do cursor
  --stop-key COMBO         tecla de emergência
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
        "key" => return Err(Error::not_implemented("a chave do HTTP")),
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
    if let Some(address) = &settings.http {
        http::serve(address)?;
    }
    let home = state::home()?;
    let desktop = platform::open(&home)?;
    let stop = Stop::new(&home);
    if stop.is_set() {
        eprintln!("deskgrip: parada de emergência ativa; retome com `deskgrip resume`");
    }
    let log = Log::new(home.join("actions.jsonl"), settings.log_text);
    let (jobs, queue) = mpsc::channel();
    let (cursor, events) = mpsc::channel();
    let dispatcher = Dispatcher::new(desktop, stop, log, settings.options.clone(), cursor.clone());
    let worker = std::thread::spawn(move || dispatcher.run(queue));
    let read_only = settings.options.read_only;
    let server = std::thread::spawn(move || {
        let served = mcp::serve_stdio(jobs, read_only);
        // A thread principal pode já ter saído.
        let _ = cursor.send(CursorEvent::Quit);
        served
    });
    overlay::run(&events);
    let crashed = |_| Error::new(Code::Platform, "o servidor caiu");
    let served = server.join().map_err(crashed)?;
    worker.join().map_err(crashed)?;
    served.map(|()| ExitCode::SUCCESS)
}

#[derive(Debug, Default)]
struct Settings {
    options: Options,
    http: Option<String>,
    log_text: bool,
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
                // Ainda não há janela do cursor para desligar.
                "--no-overlay" => {}
                "--stop-key" => return Err(Error::not_implemented("a tecla de emergência")),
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
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for line in [
            "--read-onli",
            "--max-edge",
            "--max-edge 0",
            "--settle-ms -1",
        ] {
            assert_eq!(
                parse(line).unwrap_err().code,
                Code::InvalidArgument,
                "{line}"
            );
        }
    }
}
