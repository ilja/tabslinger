//! `tabslinger mcp`: serve MCP over stdin/stdout and forward tool calls to the app socket.

use std::process::ExitCode;
use std::sync::Once;
use std::time::Duration;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    InitializeResult, ListToolsResult, PaginatedRequestParams, ServerCapabilities,
};
use rmcp::service::{NotificationContext, RequestContext};
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};

use crate::socket::{announce, call, socket_path};
use crate::socket_error::CallError;
use crate::tool_table::{mcp_tools, tool};
use crate::wire::{APP_TIMEOUT_MESSAGE, Request, Response, WIRE_VERSION};

const BRIDGE_REPLY_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ARGUMENT_BYTES: usize = 1_048_576;

const INSTRUCTIONS: &str = "Edits the song open in the TabSlinger app while the user watches. \
Call get_outline first for the document id and revision; pass both as document and \
expected_revision to every call that changes something, and use the revision each reply \
returns. Positions are exact fractions of a whole note as text; copy them from get_bars.";

struct Bridge {
    tools: Vec<rmcp::model::Tool>,
    announced: Once,
}

impl Bridge {
    /// Tell the app once who is connected. Clients since protocol 2026-07-28 do no handshake
    /// and name themselves in each request.
    fn meet(&self, client: Option<Implementation>) {
        self.announced.call_once(|| {
            if let Ok(path) = socket_path() {
                let name = client.map(|client| client.title.unwrap_or(client.name));
                announce(path, name.unwrap_or_default());
            }
        });
    }
}

impl ServerHandler for Bridge {
    fn get_info(&self) -> InitializeResult {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("tabslinger", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        self.meet(
            context
                .peer
                .peer_info()
                .map(|info| info.client_info.clone()),
        );
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        self.meet(context.client_info());
        Ok(ListToolsResult::with_all_items(self.tools.clone()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        self.meet(context.client_info());
        let name = request.name.to_string();
        if tool(&name).is_none() {
            return Err(ErrorData::invalid_params(
                format!("There is no tool {name}."),
                None,
            ));
        }
        let arguments = request.arguments.unwrap_or_default();
        let bytes = serde_json::to_vec(&serde_json::Value::Object(arguments.clone()))
            .map_or(0, |value| value.len());
        if bytes > MAX_ARGUMENT_BYTES {
            return Ok(into_call_response(Response::failure(
                "request_too_large",
                "The arguments exceed 1 MiB.",
            )));
        }
        let response = match tokio::task::spawn_blocking(move || {
            let path = socket_path().map_err(|error| match error.kind() {
                std::io::ErrorKind::Unsupported => CallError::Unavailable,
                _ => CallError::NotRunning,
            })?;
            call(
                &path,
                &Request {
                    v: WIRE_VERSION,
                    tool: name,
                    arguments,
                },
                BRIDGE_REPLY_TIMEOUT,
            )
        })
        .await
        {
            Ok(Ok(response)) => response,
            Ok(Err(error)) => error.reply(),
            Err(_) => Response::failure("app_timeout", APP_TIMEOUT_MESSAGE),
        };
        Ok(into_call_response(response))
    }
}

fn into_call_response(response: Response) -> CallToolResponse {
    let text = response
        .result
        .get("text")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let mut result = if response.is_error {
        CallToolResult::structured_error(response.result)
    } else {
        CallToolResult::structured(response.result)
    };
    if let Some(text) = text {
        result.content.push(ContentBlock::text(text));
    }
    result.into()
}

/// `tabslinger mcp`: serve MCP over stdin/stdout until stdin closes.
pub fn run_bridge() -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("tabslinger mcp: {error}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = runtime.block_on(async {
        let bridge = Bridge {
            tools: mcp_tools(),
            announced: Once::new(),
        };
        match bridge.serve(rmcp::transport::stdio()).await {
            Ok(service) => service
                .waiting()
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
            Err(error) => Err(error.to_string()),
        }
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("tabslinger mcp: {error}");
            ExitCode::FAILURE
        }
    }
}
