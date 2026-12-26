//! Sobe o servidor e a janela de teste como processos de verdade e garante que
//! nenhum dos dois sobra, nem quando o teste falha.
#![allow(dead_code, reason = "cada arquivo de teste usa uma parte")]

use std::io::{BufRead, BufReader, Lines, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{
    Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Output, Stdio,
};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use base64::Engine;
use image::RgbImage;
use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, Tool};
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::TokioChildProcess;
use serde_json::{Value, json};

const DESKGRIP: &str = env!("CARGO_BIN_EXE_deskgrip");
pub const MAGENTA: [u8; 3] = [0xFF, 0x2B, 0xD6];

/// Pasta de estado de um teste, apagada no fim.
pub struct Home(pub PathBuf);

impl Home {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// O `deskgrip` com esta pasta; `scenarios` é `None` no desktop real.
    pub fn deskgrip(&self, scenarios: Option<&str>, args: &[&str]) -> Command {
        let mut command = Command::new(DESKGRIP);
        command.args(args).env("DESKGRIP_HOME", &self.0);
        if let Some(scenarios) = scenarios {
            command
                .env("DESKGRIP_PLATFORM", "fake")
                .env("DESKGRIP_FAKE", scenarios);
        }
        command
    }

    pub fn run(&self, command: &str) -> Output {
        self.deskgrip(Some(""), &[command]).output().unwrap()
    }

    pub fn log(&self) -> String {
        std::fs::read_to_string(self.0.join("actions.jsonl")).unwrap_or_default()
    }

    /// Os eventos que a janela simulada recebeu, sem a hora.
    pub fn events(&self) -> Vec<String> {
        std::fs::read_to_string(self.0.join("fake-events.log"))
            .unwrap()
            .lines()
            .filter_map(|line| Some(line.split_once(' ')?.1.to_owned()))
            .filter(|event| event.starts_with("fixture:"))
            .collect()
    }

    /// Onde os cliques caíram, em unidades do desktop.
    pub fn clicks(&self) -> Vec<String> {
        std::fs::read_to_string(self.0.join("fake-events.log"))
            .unwrap()
            .lines()
            .filter_map(|line| line.split_once("input: click ")?.1.split(' ').next())
            .map(str::to_owned)
            .collect()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Answer {
    pub text: String,
    pub image: Option<RgbImage>,
    pub failed: bool,
}

/// O servidor com o cliente MCP da `rmcp`.
pub struct Server {
    // A ordem importa: o cliente fecha antes de a pasta ser apagada.
    client: Option<RunningService<RoleClient, ()>>,
    runtime: tokio::runtime::Runtime,
    pub home: Home,
}

impl Server {
    pub fn fake(scenarios: &str, options: &[&str]) -> Self {
        Self::start(Some(scenarios), options)
    }

    pub fn real() -> Self {
        Self::start(None, &[])
    }

    pub fn real_with(options: &[&str]) -> Self {
        Self::start(None, options)
    }

    fn start(scenarios: Option<&str>, options: &[&str]) -> Self {
        let home = Home::new();
        let mut args = vec!["serve"];
        args.extend(options);
        let command = home.deskgrip(scenarios, &args);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let client = runtime.block_on(async {
            let process = TokioChildProcess::new(tokio::process::Command::from(command)).unwrap();
            ().serve(process).await.unwrap()
        });
        Self {
            client: Some(client),
            runtime,
            home,
        }
    }

    fn client(&self) -> &RunningService<RoleClient, ()> {
        self.client.as_ref().unwrap()
    }

    pub fn tools(&self) -> Vec<Tool> {
        self.runtime
            .block_on(self.client().list_tools(None))
            .unwrap()
            .tools
    }

    pub fn call(&self, tool: &str, args: Value) -> Answer {
        let request = CallToolRequestParams::new(tool.to_owned())
            .with_arguments(args.as_object().unwrap().clone());
        let result = self
            .runtime
            .block_on(self.client().call_tool(request))
            .unwrap();
        let images: Vec<_> = result
            .content
            .iter()
            .filter_map(|block| block.as_image())
            .collect();
        assert!(images.len() <= 1, "mais de uma imagem na resposta");
        Answer {
            text: result.content[0].as_text().unwrap().text.clone(),
            image: images.first().map(|image| {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(&image.data)
                    .unwrap();
                image::load_from_memory(&bytes).unwrap().to_rgb8()
            }),
            failed: result.is_error == Some(true),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Fecha a conexão e espera o processo; se ele não sair, o transporte o mata.
        if let Some(client) = self.client.take() {
            let _ = self.runtime.block_on(client.cancel());
        }
    }
}

/// O protocolo cru, linha a linha: para os dois ciclos e para enviar sem esperar.
pub struct Raw {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    pub home: Home,
}

impl Raw {
    pub fn fake(scenarios: &str) -> Self {
        let home = Home::new();
        let mut child = home
            .deskgrip(Some(scenarios), &["serve"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Self {
            input: child.stdin.take(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            home,
        }
    }

    pub fn initialized(scenarios: &str) -> Self {
        let mut raw = Self::fake(scenarios);
        raw.initialize("2025-06-18");
        raw
    }

    pub fn initialize(&mut self, version: &str) -> Value {
        self.request(
            0,
            "initialize",
            json!({
                "protocolVersion": version,
                "capabilities": {},
                "clientInfo": {"name": "teste", "version": "1"}
            }),
        );
        let answer = self.read();
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        answer
    }

    pub fn request(&mut self, id: u32, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    pub fn call(&mut self, id: u32, tool: &str, args: Value) {
        self.request(id, "tools/call", json!({"name": tool, "arguments": args}));
    }

    pub fn send(&mut self, message: &Value) {
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{message}").unwrap();
        input.flush().unwrap();
    }

    pub fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{error}: {line:?}"))
    }

    /// Fecha a entrada, como um cliente que termina.
    pub fn close(&mut self) -> ExitStatus {
        self.input.take();
        self.child.wait().unwrap()
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// O servidor por HTTP, com o desktop simulado e a chave dele.
pub struct Web {
    child: Child,
    pub port: u16,
    pub key: String,
    pub home: Home,
    /// O que ele escreveu até começar a atender.
    pub started: String,
    // Aberta até o fim: escrever num cano fechado derrubaria o servidor.
    _errors: Lines<BufReader<ChildStderr>>,
}

impl Web {
    pub fn fake(scenarios: &str) -> Self {
        let home = Home::new();
        for port in 4320..=4329 {
            let address = format!("127.0.0.1:{port}");
            let mut child = home
                .deskgrip(Some(scenarios), &["serve", "--http", &address])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let mut started = String::new();
            let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
            while let Some(Ok(line)) = lines.next() {
                started.push_str(&line);
                if line.contains("atendendo em") {
                    let key = home.run("key").stdout;
                    return Self {
                        child,
                        port,
                        key: String::from_utf8(key).unwrap().trim().to_owned(),
                        home,
                        started,
                        _errors: lines,
                    };
                }
            }
            // Porta ocupada: outro teste está nela.
            assert_eq!(child.wait().unwrap().code(), Some(1), "{started}");
        }
        panic!("nenhuma porta livre de 4320 a 4329");
    }

    /// O código da resposta e o corpo. `headers` entra depois dos de sempre.
    pub fn post(&self, key: Option<&str>, headers: &[(&str, &str)], body: &Value) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        let body = body.to_string();
        let mut head = format!(
            "POST /mcp HTTP/1.1\r\nConnection: close\r\nContent-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\nContent-Length: {}\r\n",
            body.len()
        );
        if !headers.iter().any(|(name, _)| *name == "Host") {
            head.push_str(&format!("Host: 127.0.0.1:{}\r\n", self.port));
        }
        if let Some(key) = key {
            head.push_str(&format!("Authorization: Bearer {key}\r\n"));
        }
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        stream
            .write_all(format!("{head}\r\n{body}").as_bytes())
            .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let code = head.split(' ').nth(1).unwrap().parse().unwrap();
        (code, body.to_owned())
    }

    /// O texto da ferramenta e se ela falhou.
    pub fn call(&self, tool: &str, args: Value) -> (String, bool) {
        let request = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": tool, "arguments": args}
        });
        let (code, body) = self.post(Some(&self.key), &[], &request);
        assert_eq!(code, 200, "{body}");
        let answer: Value = serde_json::from_str(&body).unwrap();
        let result = &answer["result"];
        (
            result["content"][0]["text"].as_str().unwrap().to_owned(),
            result["isError"] == json!(true),
        )
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A janela de teste. Compile antes: `cargo build -p fixture`.
pub struct Fixture {
    child: Child,
    lines: Receiver<String>,
    seen: Vec<String>,
}

impl Fixture {
    pub fn open() -> Self {
        Self::start(&mut Self::command())
    }

    /// Numa sessão Wayland, a mesma janela como programa do X11.
    pub fn open_in_xwayland() -> Self {
        Self::start(Self::command().env_remove("WAYLAND_DISPLAY"))
    }

    /// A segunda janela abre com o mesmo título da primeira.
    pub fn open_with_twins() -> Self {
        Self::start(Self::command().env("FIXTURE_TWINS", "1"))
    }

    fn command() -> Command {
        Command::new(
            PathBuf::from(DESKGRIP)
                .with_file_name(format!("fixture{}", std::env::consts::EXE_SUFFIX)),
        )
    }

    fn start(command: &mut Command) -> Self {
        let mut child = command
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| panic!("rode antes `cargo build -p fixture`: {error}"));
        let output = BufReader::new(child.stdout.take().unwrap());
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        let mut fixture = Self {
            child,
            lines,
            seen: Vec::new(),
        };
        match fixture.lines.recv_timeout(Duration::from_secs(30)) {
            Ok(line) => fixture.seen.push(line),
            Err(error) => panic!("a janela de teste não abriu: {error}"),
        }
        fixture.settle();
        fixture
    }

    /// Espera a janela parar de falar. Ao abrir, o gerenciador de janelas põe a
    /// moldura e a janela muda de lugar.
    pub fn settle(&mut self) {
        while let Ok(line) = self.lines.recv_timeout(Duration::from_secs(1)) {
            self.seen.push(line);
        }
    }

    /// Espera uma linha que comece assim e devolve o resto dela.
    pub fn wait_for(&mut self, start: &str) -> String {
        let limit = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(index) = self.seen.iter().position(|line| line.starts_with(start)) {
                return self.seen.remove(index)[start.len()..].trim().to_owned();
            }
            let left = limit.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => self.seen.push(line),
                Err(_) => panic!(
                    "a janela de teste não disse `{start}`; disse {:#?}",
                    self.seen
                ),
            }
        }
    }

    /// Esquerda, topo, largura e altura do controle, na unidade do desktop, pela
    /// última linha que a janela escreveu sobre ele.
    pub fn rect(&self, name: &str) -> [f64; 4] {
        let start = format!("fixture: rect {name} ");
        let values = self
            .seen
            .iter()
            .rev()
            .find_map(|line| line.strip_prefix(&start))
            .unwrap_or_else(|| panic!("sem posição de {name}: {:#?}", self.seen));
        let values: Vec<f64> = values
            .split(' ')
            .map(|value| value.parse().unwrap())
            .collect();
        values.try_into().unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// As suítes `real_*` movem o ponteiro e escrevem de verdade.
pub fn require_a_test_machine() {
    assert_eq!(
        std::env::var("DESKGRIP_E2E").as_deref(),
        Ok("1"),
        "esta suíte move o ponteiro e digita; rode com DESKGRIP_E2E=1"
    );
}

/// O que a resposta de `screen` diz: tamanho da imagem e o retângulo do desktop.
#[derive(Debug, Clone, Copy)]
pub struct Shown {
    pub width: f64,
    pub height: f64,
    area: [f64; 4],
}

impl Shown {
    pub fn read(text: &str) -> Self {
        let line = text.lines().next().unwrap_or_default();
        let numbers: Vec<f64> = line
            .split_once("imagem ")
            .unwrap_or_else(|| panic!("{text}"))
            .1
            .split(|character: char| !(character.is_ascii_digit() || "-.".contains(character)))
            .filter_map(|part| part.parse().ok())
            .collect();
        let [width, height, area @ ..] = <[f64; 6]>::try_from(numbers).unwrap();
        Self {
            width,
            height,
            area,
        }
    }

    /// O pixel no centro de um retângulo do desktop.
    pub fn pixel(&self, [x, y, width, height]: [f64; 4]) -> (u32, u32) {
        let [left, top, area_width, area_height] = self.area;
        (
            ((x + width / 2.0 - left) * self.width / area_width) as u32,
            ((y + height / 2.0 - top) * self.height / area_height) as u32,
        )
    }
}

/// Quantos pixels do magenta do cursor há perto do ponto.
pub fn magenta_near(image: &RgbImage, x: u32, y: u32) -> usize {
    let close = |pixel: &image::Rgb<u8>| {
        pixel
            .0
            .iter()
            .zip(MAGENTA)
            .all(|(actual, wanted)| actual.abs_diff(wanted) < 60)
    };
    let (right, bottom) = ((x + 16).min(image.width()), (y + 24).min(image.height()));
    (y..bottom)
        .flat_map(|row| (x..right).map(move |column| (column, row)))
        .filter(|(column, row)| close(image.get_pixel(*column, *row)))
        .count()
}
