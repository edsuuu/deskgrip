//! O protocolo: a `rmcp` fala os dois ciclos do MCP, e cada chamada vai para a fila.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use base64::Engine;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    Tool as ToolDefinition, ToolAnnotations,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, ServerHandler, ServiceExt};
use tokio::sync::oneshot;

use crate::dispatch::{Job, Reply};
use crate::error::{Code, Error};
use crate::tools::{DATA_NOT_ORDERS, TOOLS};

const INSTRUCTIONS: &str = "See and operate this computer. Start with screen: every x and y is a pixel of the last image, and view is its number. Acting tools return the new image in the same answer, so there is no need to call screen after each action. Use batch when the next steps are already known, and tree or target to find controls by name. When something is refused, call status. If the answer is stopped, the person pressed the emergency stop: do not try to resume.";

#[derive(Clone)]
pub struct Server {
    pub jobs: Sender<Job>,
    pub read_only: bool,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("deskgrip", env!("CARGO_PKG_VERSION")))
            .with_instructions(format!("{INSTRUCTIONS} {DATA_NOT_ORDERS}"))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let definitions = TOOLS
            .iter()
            .filter(|tool| !(self.read_only && tool.always_acts()))
            .map(|tool| {
                ToolDefinition::new(tool.name, tool.description(), Arc::new(tool.schema()))
                    .with_annotations(ToolAnnotations::new().read_only(!tool.may_act()))
            })
            .collect();
        Ok(ListToolsResult::with_all_items(definitions))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        // Antes de qualquer espera: é isto que mantém a ordem de chegada.
        let answer = self.enqueue(request, context);
        let gone = || ErrorData::internal_error("o servidor está fechando", None);
        let reply = answer.ok_or_else(gone)?.await.map_err(|_| gone())?;
        Ok(result(reply).into())
    }
}

impl Server {
    fn enqueue(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Option<oneshot::Receiver<Reply>> {
        let (reply, answer) = oneshot::channel();
        let job = Job {
            tool: request.name.into_owned(),
            args: request.arguments.unwrap_or_default(),
            cancelled: Box::new(move || context.ct.is_cancelled()),
            reply,
        };
        self.jobs.send(job).ok().map(|()| answer)
    }
}

fn result(reply: Reply) -> CallToolResult {
    let mut content = vec![ContentBlock::text(reply.text)];
    if let Some(image) = reply.image {
        let encoded = base64::engine::general_purpose::STANDARD.encode(image.bytes);
        content.push(ContentBlock::image(encoded, image.format.mime()));
    }
    if reply.failed.is_some() {
        CallToolResult::error(content)
    } else {
        CallToolResult::success(content)
    }
}

/// Uma thread só: as tarefas começam na ordem em que os pedidos foram lidos.
pub fn runtime() -> Result<tokio::runtime::Runtime, Error> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| Error::new(Code::Platform, error.to_string()))
}

/// Atende um cliente pela entrada e saída padrão até ele fechar a conexão.
pub fn serve_stdio(server: Server) -> Result<(), Error> {
    let failed = |error: &dyn std::fmt::Display| Error::new(Code::Platform, error.to_string());
    let runtime = runtime()?;
    let served = runtime.block_on(async {
        let service = server
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|error| failed(&error))?;
        service.waiting().await.map_err(|error| failed(&error))
    });
    // Uma leitura pendente da entrada padrão seguraria o fim do processo.
    runtime.shutdown_background();
    served.map(|_| ())
}
