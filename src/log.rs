//! Registro local: uma linha JSON por chamada, sem nenhum texto digitado ou lido.

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::error::Code;
use crate::tools::{self, Args};

const MAX_BYTES: u64 = 10 * 1024 * 1024;

pub struct Log {
    file: PathBuf,
    max_bytes: u64,
    /// `--log-text`: grava os textos dos argumentos.
    keep_text: bool,
    warned: bool,
}

/// O que se grava do resultado: código e tamanhos. Texto devolvido e mensagem
/// de erro não têm onde entrar.
#[derive(Debug, Clone, Copy, Default)]
pub struct Outcome {
    pub code: Option<Code>,
    pub chars: usize,
    pub image: Option<(u32, u32)>,
}

impl Log {
    pub fn new(file: PathBuf, keep_text: bool) -> Self {
        Self {
            file,
            max_bytes: MAX_BYTES,
            keep_text,
            warned: false,
        }
    }

    /// Falha no registro não derruba a ação: avisa uma vez no erro padrão.
    pub fn append(&mut self, tool: &str, args: &Args, outcome: Outcome, took: Duration) {
        let known = tools::find(tool).is_ok();
        let mut entry = json!({
            "time": rfc3339(SystemTime::now()),
            "tool": if known { tool } else { "unknown" },
            "args": if self.keep_text { args.clone() } else { redact(tool, args) },
            "result": outcome.code.map_or("ok", Code::as_str),
            "chars": outcome.chars,
            "ms": took.as_millis() as u64,
        });
        if let Some((width, height)) = outcome.image {
            entry["image"] = json!([width, height]);
        }
        if let Err(error) = self.write(&format!("{entry}\n"))
            && !self.warned
        {
            self.warned = true;
            eprintln!("deskgrip: não consegui gravar o registro: {error}");
        }
    }

    /// A linha inteira sai em uma escrita, para dois servidores não se misturarem.
    fn write(&self, line: &str) -> std::io::Result<()> {
        let size = std::fs::metadata(&self.file).map_or(0, |data| data.len());
        if size + line.len() as u64 > self.max_bytes {
            // ponytail: dois servidores que virem o arquivo no mesmo instante
            // perdem um `.1`; trava em arquivo se isso importar.
            std::fs::rename(&self.file, self.file.with_extension("jsonl.1"))?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(&self.file)?.write_all(line.as_bytes())
    }
}

/// Troca por `{"chars": N}` o que a pessoa digitaria e o que a ferramenta não conhece.
pub fn redact(tool: &str, args: &Args) -> Args {
    let schema = tools::find(tool)
        .map(tools::Tool::schema)
        .unwrap_or_default();
    let known = tools::object(&schema, "properties");
    args.iter()
        .map(|(name, value)| {
            let is_secret = matches!(
                (tool, name.as_str()),
                ("type" | "clipboard", "text") | ("element", "value")
            );
            if !known.contains_key(name) {
                // O nome também pode ser o texto fora do lugar.
                return ("unknown".to_owned(), hidden(value));
            }
            if is_secret {
                return (name.clone(), hidden(value));
            }
            if (tool, name.as_str()) == ("batch", "actions") {
                return (name.clone(), redact_steps(value));
            }
            (name.clone(), value.clone())
        })
        .collect()
}

fn redact_steps(actions: &Value) -> Value {
    let Some(steps) = actions.as_array() else {
        return hidden(actions);
    };
    let redacted = steps.iter().map(|step| {
        let tool = step.get("tool").and_then(Value::as_str).unwrap_or_default();
        match step.get("args") {
            _ if tools::find(tool).is_err() => hidden(step),
            None => json!({"tool": tool}),
            Some(Value::Object(args)) => json!({"tool": tool, "args": redact(tool, args)}),
            Some(other) => json!({"tool": tool, "args": hidden(other)}),
        }
    });
    redacted.collect()
}

fn hidden(value: &Value) -> Value {
    let chars = value.as_str().map_or_else(
        || value.to_string().chars().count(),
        |text| text.chars().count(),
    );
    json!({"chars": chars})
}

/// Hora em UTC, com milissegundos.
fn rfc3339(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = since.as_secs();
    let (year, month, day) = civil_date(seconds / 86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60,
        since.subsec_millis()
    )
}

/// Dias desde 1970 para o calendário, contando o ano a partir de março.
fn civil_date(days: u64) -> (u64, u64, u64) {
    let days = days + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    (year_of_era + era * 400 + u64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    fn args(value: Value) -> Args {
        value.as_object().unwrap().clone()
    }

    fn temporary(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("deskgrip-log-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn typed_text_becomes_a_count_also_inside_a_batch() {
        let secret = "segredo da Ana";
        let step = |tool: &str, args: Value| json!({"tool": tool, "args": args});
        let batch = args(json!({"actions": [
            step("type", json!({"text": secret})),
            step("element", json!({"target": "text_field", "action": "set_value", "value": secret})),
            step("clipboard", json!({"action": "set", "text": secret})),
            step("type", json!({"txt": secret})),
            step("type", json!({secret: 1})),
            step("type", json!(secret)),
            step(secret, json!({"text": secret})),
        ]}));
        let written = Value::Object(redact("batch", &batch)).to_string();
        assert!(!written.contains("segredo"), "{written}");
        assert!(
            written.contains(r#"{"args":{"text":{"chars":14}},"tool":"type"}"#),
            "{written}"
        );

        let loose = Value::Object(redact("batch", &args(json!({"actions": secret})))).to_string();
        assert!(!loose.contains("segredo"));
        let click = args(json!({"x": 1, "y": 2}));
        assert_eq!(redact("click", &click), click);
    }

    #[test]
    fn error_message_never_reaches_the_file() {
        let folder = temporary("erro");
        let file = folder.join("actions.jsonl");
        let error = Error::new(Code::Unsupported, "sem tecla para 'segredo' na posição 3");
        let outcome = Outcome {
            code: Some(error.code),
            chars: error.message.chars().count(),
            image: None,
        };
        let mut log = Log::new(file.clone(), false);
        log.append(
            "type",
            &args(json!({"text": "segredo"})),
            outcome,
            Duration::from_millis(7),
        );
        let written = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(!written.contains("segredo"), "{written}");
        let line: Value = serde_json::from_str(&written).unwrap();
        assert_eq!(line["result"], "unsupported");
        assert_eq!(line["args"]["text"]["chars"], 7);
        assert_eq!(line["ms"], 7);
    }

    #[test]
    fn rotates_and_stays_private() {
        let folder = temporary("rotação");
        let file = folder.join("actions.jsonl");
        let mut log = Log::new(file.clone(), false);
        log.max_bytes = 300;
        for _ in 0..4 {
            log.append("status", &Args::new(), Outcome::default(), Duration::ZERO);
        }
        let sizes = ["actions.jsonl", "actions.jsonl.1"]
            .map(|name| std::fs::metadata(folder.join(name)).unwrap().len());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(
            sizes.iter().all(|size| (1..=300).contains(size)),
            "{sizes:?}"
        );
    }

    #[test]
    fn writes_the_hour_in_utc() {
        let at = |seconds| rfc3339(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(at(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(at(951_782_400), "2000-02-29T00:00:00.000Z");
        assert_eq!(at(1_798_239_661), "2026-12-25T23:01:01.000Z");
    }
}
