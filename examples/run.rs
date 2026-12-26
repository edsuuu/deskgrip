//! Cliente MCP pequeno: abre o `deskgrip` compilado ao lado, faz as chamadas de um
//! arquivo, uma por vez, e guarda as imagens e a sessão numa pasta.
//!
//! ```text
//! cargo build --release --bins --examples
//! DESKGRIP_PLATFORM=fake cargo run --release --example run -- examples/tarefa.json saida
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use base64::Engine;
use rmcp::ServiceExt;
use rmcp::model::CallToolRequestParams;
use rmcp::transport::TokioChildProcess;
use serde_json::{Value, json};

type Failure = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [task, folder] = args.as_slice() else {
        eprintln!("uso: run TAREFA.json PASTA");
        return ExitCode::FAILURE;
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("o Tokio não abriu");
    match runtime.block_on(run(Path::new(task), Path::new(folder))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("run: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(task: &Path, folder: &Path) -> Result<(), Failure> {
    let steps: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(task)?)?;
    std::fs::create_dir_all(folder)?;
    let server = tokio::process::Command::new(deskgrip()?);
    let client = ().serve(TokioChildProcess::new(server)?).await?;
    let tools = client.list_all_tools().await?;
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    println!("{} ferramentas: {}", names.len(), names.join(", "));

    let mut calls = Vec::new();
    let mut images = 0;
    let mut failed = None;
    for step in &steps {
        let tool = step["tool"].as_str().ok_or("passo sem `tool`")?;
        let args = step["args"].as_object().cloned().unwrap_or_default();
        let request = CallToolRequestParams::new(tool.to_owned()).with_arguments(args);
        let started = Instant::now();
        let result = client.call_tool(request).await?;
        let took = started.elapsed().as_millis() as u64;
        let text = result
            .content
            .iter()
            .find_map(|block| Some(block.as_text()?.text.clone()))
            .unwrap_or_default();
        let mut call = json!({"tool": tool, "args": step["args"], "text": text, "ms": took});
        if let Some(image) = result.content.iter().find_map(|block| block.as_image()) {
            images += 1;
            let extension = image.mime_type.trim_start_matches("image/");
            let name = format!("{images:02}.{}", extension.replace("jpeg", "jpg"));
            let bytes = base64::engine::general_purpose::STANDARD.decode(&image.data)?;
            std::fs::write(folder.join(&name), bytes)?;
            call["image"] = json!(name);
        }
        println!(
            "{took:>5} ms  {tool}: {}",
            text.lines().next().unwrap_or_default()
        );
        calls.push(call);
        if result.is_error == Some(true) {
            failed = Some(format!("`{tool}` falhou: {text}"));
            break;
        }
    }
    client.cancel().await?;

    let is_fake = std::env::var("DESKGRIP_PLATFORM").is_ok_and(|platform| platform == "fake");
    let session = json!({
        "system": if is_fake { "simulado" } else { std::env::consts::OS },
        "calls": calls,
    });
    let file = folder.join("sessao.json");
    std::fs::write(&file, serde_json::to_string_pretty(&session)?)?;
    println!("{images} imagens e a sessão em {}", folder.display());
    failed.map_or(Ok(()), |reason| Err(reason.into()))
}

/// O executável da mesma compilação: o exemplo fica em `examples/`, ao lado dele.
fn deskgrip() -> Result<PathBuf, Failure> {
    let example = std::env::current_exe()?;
    let folder = example
        .ancestors()
        .nth(2)
        .ok_or("exemplo fora de `target`")?;
    let path = folder.join(format!("deskgrip{}", std::env::consts::EXE_SUFFIX));
    if !path.exists() {
        return Err(
            "falta o deskgrip; rode antes `cargo build --release --bins --examples`".into(),
        );
    }
    Ok(path)
}
