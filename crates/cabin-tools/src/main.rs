//! `cabin`: design cabins from an AI (MCP), another program (HTTP) or the command line.

mod http;
mod mcp;
mod tools;

use cabin_core::store::Store;
use serde_json::{Map, Value};
use std::process::ExitCode;
use tools::{TOOLS, Tool, find};

fn help() -> String {
    let mut text = String::from(
        "\
cabin [--dir FOLDER] COMMAND

  mcp                    serve AI programs over MCP (standard input and output)
  http [--port 7878]     serve programs on this computer over HTTP
  help TOOL              a tool's arguments
  TOOL key=value ...     run a tool, for example:
                           cabin add_furniture cabin=Mökki kind=sofa x=2000 y=300
  TOOL '{...}'           the same with the arguments as JSON

  --dir FOLDER           the saved cabins (default: ~/Documents/Cabindesign)

Tools:
",
    );
    for t in TOOLS {
        text += &format!("  {:<15} {}\n", t.name, t.description);
    }
    text
}

fn tool_help(tool: &Tool) -> String {
    let schema = Value::Object(tool.schema());
    format!(
        "{}: {}\n\n{}",
        tool.name,
        tool.description,
        serde_json::to_string_pretty(&schema).expect("a schema is JSON")
    )
}

/// `key=value` words, or one JSON object. A value is JSON if it can be, except where the tool
/// wants text: a cabin may be named 1.
fn arguments(tool: &Tool, words: &[String]) -> Result<Value, String> {
    if let [word] = words
        && word.trim_start().starts_with('{')
    {
        return serde_json::from_str(word).map_err(|e| format!("not JSON: {e}"));
    }
    let schema = tool.schema();
    let mut args = Map::new();
    for word in words {
        let (key, value) = word
            .split_once('=')
            .ok_or_else(|| format!("{word:?} is not key=value"))?;
        let text = schema["properties"][key]["type"] == "string";
        let value = match serde_json::from_str(value) {
            Ok(json) if !text => json,
            _ => Value::String(value.to_owned()),
        };
        if args.insert(key.to_owned(), value).is_some() {
            return Err(format!("{key} is given twice"));
        }
    }
    Ok(Value::Object(args))
}

/// Takes `--name value` out of the words.
fn option(words: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(at) = words.iter().position(|w| w == name) else {
        return Ok(None);
    };
    if at + 1 >= words.len() {
        return Err(format!("{name} needs a value"));
    }
    words.remove(at);
    Ok(Some(words.remove(at)))
}

fn run(mut words: Vec<String>) -> Result<(), String> {
    let dir = option(&mut words, "--dir")?;
    let store = Store::new(dir.map_or_else(Store::default_dir, Into::into));
    let runtime = || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
    };
    let port = option(&mut words, "--port")?;
    let command = match words.is_empty() {
        true => "help".to_owned(),
        false => words.remove(0),
    };
    match command.as_str() {
        "mcp" => runtime()?.block_on(mcp::serve(store)),
        "http" => {
            let port = port.as_deref().unwrap_or("7878");
            let port = port.parse().map_err(|_| format!("bad port {port}"))?;
            runtime()?.block_on(http::serve(store, port))
        }
        "help" | "--help" | "-h" => {
            match words.first() {
                None => print!("{}", help()),
                Some(name) => {
                    let tool = find(name).ok_or_else(|| format!("no tool named {name:?}"))?;
                    println!("{}", tool_help(tool));
                }
            }
            Ok(())
        }
        name => {
            let tool = find(name).ok_or_else(|| format!("no command {name:?}; see cabin help"))?;
            let done = tool.call(&store, arguments(tool, &words)?)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&done).expect("a result is JSON")
            );
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
