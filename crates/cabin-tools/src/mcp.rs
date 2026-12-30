//! The tools over MCP, on standard input and output.

use crate::tools::{INSTRUCTIONS, TOOLS, find};
use cabin_core::store::Store;
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
        ToolAnnotations,
    },
    service::RequestContext,
};
use serde_json::Value;
use std::sync::Arc;

struct Server {
    store: Store,
}

fn describe(t: &crate::tools::Tool) -> Tool {
    Tool::new(t.name, t.description, Arc::new(t.schema()))
        .with_title(t.title)
        .with_annotations(
            ToolAnnotations::new()
                .read_only(t.read_only)
                .destructive(t.destructive)
                .open_world(false),
        )
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "cabindesign",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(
            TOOLS.iter().map(describe).collect(),
        ))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        find(name).map(describe)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(tool) = find(&request.name) else {
            let message = format!("unknown tool {}", request.name);
            return Err(ErrorData::invalid_params(message, None));
        };
        let args = Value::Object(request.arguments.unwrap_or_default());
        // A mistake in the arguments goes to the model as a result, so it can try again.
        Ok(match tool.call(&self.store, args) {
            Ok(value) => CallToolResult::structured(value),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error)]),
        }
        .into())
    }
}

pub async fn serve(store: Store) -> Result<(), String> {
    let server = Server { store };
    let running = server
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|e| e.to_string())?;
    running.waiting().await.map_err(|e| e.to_string())?;
    Ok(())
}
