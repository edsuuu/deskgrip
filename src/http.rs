//! HTTP só neste computador e com chave. O protocolo é o da `rmcp`, sem sessão e
//! com resposta em JSON.

use std::io::{ErrorKind, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::http::header::{AUTHORIZATION, WWW_AUTHENTICATE};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::{StreamableHttpServerConfig, StreamableHttpService};

use crate::error::{Code, Error};
use crate::mcp::{self, Server};

const PATH: &str = "/mcp";
const HOSTS: [&str; 3] = ["127.0.0.1", "localhost", "::1"];
const ORIGINS: [&str; 6] = [
    "http://127.0.0.1:*",
    "http://localhost:*",
    "http://[::1]:*",
    "https://127.0.0.1:*",
    "https://localhost:*",
    "https://[::1]:*",
];

/// A porta já aberta e a chave que ela pede.
pub struct Http {
    listener: TcpListener,
    key: String,
}

impl Http {
    pub fn open(address: &str, home: &Path) -> Result<Self, Error> {
        let address = loopback(address)?;
        let key = key(home)?;
        let listener = TcpListener::bind(address).map_err(|error| {
            let reason = if error.kind() == ErrorKind::AddrInUse {
                "a porta já está em uso; escolha outra".to_owned()
            } else {
                error.to_string()
            };
            Error::new(
                Code::Platform,
                format!("não consegui atender em {address}: {reason}"),
            )
        })?;
        Ok(Self { listener, key })
    }

    /// Atende até o processo ser encerrado.
    /// ponytail: um sinal no meio de um arrasto encerra sem soltar o botão;
    /// ligar o recurso `signal` do Tokio se isso aparecer.
    pub fn serve(self, server: Server) -> Result<(), Error> {
        let failed = |error: std::io::Error| Error::new(Code::Platform, error.to_string());
        let config = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            .with_allowed_hosts(HOSTS)
            .with_allowed_origins(ORIGINS)
            .enforce_origin_validation();
        let service = StreamableHttpService::new(
            move || Ok(server.clone()),
            Arc::new(NeverSessionManager::default()),
            config,
        );
        let router =
            axum::Router::new()
                .route_service(PATH, service)
                .layer(middleware::from_fn_with_state(
                    Arc::<str>::from(self.key),
                    require_key,
                ));
        let address = self.listener.local_addr().map_err(failed)?;
        self.listener.set_nonblocking(true).map_err(failed)?;
        mcp::runtime()?.block_on(async {
            let listener = tokio::net::TcpListener::from_std(self.listener).map_err(failed)?;
            eprintln!(
                "deskgrip: atendendo em http://{address}{PATH}; a chave sai em `deskgrip key`"
            );
            axum::serve(listener, router).await.map_err(failed)
        })
    }
}

fn loopback(address: &str) -> Result<SocketAddr, Error> {
    let numeric = address
        .strip_prefix("localhost:")
        .map_or_else(|| address.to_owned(), |port| format!("127.0.0.1:{port}"));
    numeric
        .parse::<SocketAddr>()
        .ok()
        .filter(|address| address.ip().is_loopback())
        .ok_or_else(|| {
            Error::invalid(format!(
                "--http só atende neste computador, como em 127.0.0.1:4320; veio `{address}`"
            ))
        })
}

async fn require_key(State(key): State<Arc<str>>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok()?.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, given)| given.trim());
    if given.is_some_and(|given| is_same(given.as_bytes(), key.as_bytes())) {
        return next.run(request).await;
    }
    (
        StatusCode::UNAUTHORIZED,
        [(WWW_AUTHENTICATE, "Bearer")],
        "falta a chave: Authorization: Bearer CHAVE, a de `deskgrip key`\n",
    )
        .into_response()
}

/// Leva o mesmo tempo acertando ou errando qualquer parte da chave.
fn is_same(given: &[u8], key: &[u8]) -> bool {
    let difference = given.iter().zip(key).fold(0, |difference, (one, other)| {
        std::hint::black_box(difference | (one ^ other))
    });
    given.len() == key.len() && difference == 0
}

/// A de `DESKGRIP_KEY`, ou a de `http.key`, criada na primeira vez.
pub fn key(home: &Path) -> Result<String, Error> {
    if let Some(key) = std::env::var("DESKGRIP_KEY")
        .ok()
        .filter(|key| !key.is_empty())
    {
        return Ok(key);
    }
    let file = home.join("http.key");
    let failed = |error: &dyn std::fmt::Display| {
        Error::new(
            Code::Platform,
            format!("chave em {}: {error}", file.display()),
        )
    };
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(&file) {
        Ok(mut created) => {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes).map_err(|error| failed(&error))?;
            let key: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            created
                .write_all(key.as_bytes())
                .map_err(|error| failed(&error))?;
            Ok(key)
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let key = std::fs::read_to_string(&file).map_err(|error| failed(&error))?;
            let key = key.trim();
            if key.is_empty() {
                return Err(failed(&"o arquivo está vazio; apague-o para criar outra"));
            }
            Ok(key.to_owned())
        }
        Err(error) => Err(failed(&error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_accepted() {
        for address in ["127.0.0.1:4320", "localhost:4329", "[::1]:4320"] {
            assert!(loopback(address).is_ok(), "{address}");
        }
        for address in [
            "0.0.0.0:4321",
            "192.168.0.2:4321",
            "[::]:4321",
            "exemplo.com:4321",
            "127.0.0.1",
            "localhost.exemplo.com:4321",
        ] {
            let error = loopback(address).expect_err(address);
            assert_eq!(error.code, Code::InvalidArgument);
        }
    }

    #[test]
    fn a_key_only_matches_itself() {
        assert!(is_same(b"abc", b"abc"));
        for given in ["", "ab", "abd", "abcd"] {
            assert!(!is_same(given.as_bytes(), b"abc"), "{given}");
        }
    }
}
