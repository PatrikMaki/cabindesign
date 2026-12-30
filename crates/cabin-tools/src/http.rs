//! The tools over HTTP, for programs on this computer only.
//!
//! Web pages in the user's browser can reach local ports too. They are kept out: a request must
//! name this computer as its host (a foreign name pointed here does not), come from no web page
//! (no foreign `Origin`), and send JSON as `application/json`, which a page cannot do unasked.

use crate::tools::{INSTRUCTIONS, TOOLS, find};
use axum::{
    Router,
    body::Bytes,
    extract::{Path, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use cabin_core::store::Store;
use serde_json::{Map, Value, json};
use tokio::net::TcpListener;

fn answer(status: StatusCode, body: Value) -> Response {
    let kind = [(header::CONTENT_TYPE, "application/json")];
    (status, kind, body.to_string()).into_response()
}

fn error(status: StatusCode, message: impl Into<String>) -> Response {
    answer(status, json!({ "error": message.into() }))
}

/// Whether a host, with or without a port, is this computer.
fn is_local(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    ["localhost", "127.0.0.1", "[::1]"].contains(&name)
}

fn from_here(headers: &HeaderMap) -> bool {
    let header = |name| headers.get(name).map(|v| v.to_str().unwrap_or("?"));
    let origin_ok = header(header::ORIGIN).is_none_or(|o| {
        o.strip_prefix("http://")
            .or(o.strip_prefix("https://"))
            .is_some_and(is_local)
    });
    origin_ok && header(header::HOST).is_some_and(is_local)
}

async fn local_only(request: Request, next: Next) -> Response {
    if !from_here(request.headers()) {
        return error(StatusCode::FORBIDDEN, "only for programs on this computer");
    }
    next.run(request).await
}

async fn index() -> Response {
    let tools: Vec<Value> = TOOLS
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "read_only": t.read_only,
                "input_schema": t.schema(),
            })
        })
        .collect();
    answer(
        StatusCode::OK,
        json!({
            "instructions": INSTRUCTIONS,
            "use": "POST /tools/{name} with the arguments as a JSON object",
            "tools": tools,
        }),
    )
}

async fn openapi() -> Response {
    let mut paths = Map::new();
    for t in TOOLS {
        let mut schema = t.schema();
        // References to a schema's own definitions would not be found from the root.
        let own = schema.remove("$defs").unwrap_or(json!({}));
        let mut schema = Value::Object(schema);
        inline(&mut schema, &own);
        paths.insert(
            format!("/tools/{}", t.name),
            json!({ "post": {
                "operationId": t.name,
                "summary": t.title,
                "description": t.description,
                "requestBody": { "required": true, "content": { "application/json": { "schema": schema } } },
                "responses": {
                    "200": { "description": "Done", "content": { "application/json": { "schema": { "type": "object" } } } },
                    "400": { "description": "The arguments do not work; `error` tells why" },
                },
            }}),
        );
    }
    answer(
        StatusCode::OK,
        json!({
            "openapi": "3.1.0",
            "info": {
                "title": "Cabindesign",
                "version": env!("CARGO_PKG_VERSION"),
                "description": INSTRUCTIONS,
            },
            "paths": paths,
        }),
    )
}

/// Puts definitions in the place of references to them.
fn inline(schema: &mut Value, definitions: &Value) {
    match schema {
        Value::Object(map) => {
            let name = map
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.strip_prefix("#/$defs/"));
            if let Some(definition) = name.and_then(|n| definitions.get(n)).cloned() {
                map.remove("$ref");
                if let Value::Object(definition) = definition {
                    for (key, value) in definition {
                        map.entry(key).or_insert(value);
                    }
                }
            }
            map.values_mut().for_each(|v| inline(v, definitions));
        }
        Value::Array(list) => list.iter_mut().for_each(|v| inline(v, definitions)),
        _ => {}
    }
}

async fn run(
    State(store): State<Store>,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(tool) = find(&name) else {
        return error(StatusCode::NOT_FOUND, format!("no tool named {name:?}"));
    };
    let json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(';').next().unwrap_or("").trim() == "application/json");
    if !json {
        return error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "send the arguments as Content-Type: application/json",
        );
    }
    let args = match body.is_empty() {
        true => json!({}),
        false => match serde_json::from_slice(&body) {
            Ok(args) => args,
            Err(e) => return error(StatusCode::BAD_REQUEST, format!("not JSON: {e}")),
        },
    };
    match tool.call(&store, args) {
        Ok(value) => answer(StatusCode::OK, value),
        Err(e) => error(StatusCode::BAD_REQUEST, e),
    }
}

pub async fn serve(store: Store, port: u16) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| format!("port {port}: {e}"))?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    println!("http://{address}");
    let app = Router::new()
        .route("/", get(index))
        .route("/openapi.json", get(openapi))
        .route("/tools/{name}", post(run))
        .layer(middleware::from_fn(local_only))
        .with_state(store);
    axum::serve(listener, app).await.map_err(|e| e.to_string())
}
