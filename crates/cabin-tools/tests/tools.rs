//! Runs the real program over each of its three ways in.

use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("cabin-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
    fn program(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_cabin"));
        c.arg("--dir").arg(&self.0);
        c
    }
    fn cli(&self, words: &[&str]) -> Result<Value, String> {
        let out = self.program().args(words).output().unwrap();
        if out.status.success() {
            Ok(serde_json::from_slice(&out.stdout).unwrap())
        } else {
            Err(String::from_utf8(out.stderr).unwrap())
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn part(cabin: &Value, id: &Value) -> Value {
    let parts = cabin["parts"].as_array().unwrap();
    parts.iter().find(|p| p["id"] == *id).cloned().unwrap()
}

#[test]
fn a_cabin_from_the_command_line() {
    let f = Folder::new("cli");
    assert_eq!(f.cli(&["list_cabins"]).unwrap()["cabins"], json!([]));
    // A name that looks like a number is still a name.
    f.cli(&["create_cabin", "cabin=1"]).unwrap();
    let sofa = f
        .cli(&["add_furniture", "cabin=1", "kind=sofa", "x=300", "y=300"])
        .unwrap();
    let get = || f.cli(&["get_cabin", "cabin=1"]).unwrap();
    assert_eq!(part(&get(), &sofa["id"])["width"], 1900);

    let id = format!("id={}", sofa["id"]);
    f.cli(&[
        "update_part",
        "cabin=1",
        &id,
        r#"changes={"x":1000,"quarter_turns":1}"#,
    ])
    .unwrap();
    let moved = part(&get(), &sofa["id"]);
    assert_eq!(
        (&moved["x"], &moved["quarter_turns"]),
        (&json!(1000), &json!(1))
    );

    // Undo works from one run to the next, down to the first change.
    f.cli(&["undo", "cabin=1"]).unwrap();
    assert_eq!(part(&get(), &sofa["id"])["x"], 300);
    f.cli(&["undo", "cabin=1"]).unwrap();
    assert_eq!(get()["parts"].as_array().unwrap().len(), 1);
    assert!(f.cli(&["undo", "cabin=1"]).unwrap_err().contains("nothing"));
}

#[test]
fn mistakes_are_told_and_change_nothing() {
    let f = Folder::new("mistakes");
    f.cli(&["create_cabin", "cabin=A", "from=example"]).unwrap();
    let before = std::fs::read(f.0.join("A.json")).unwrap();
    for (words, told) in [
        (vec!["create_cabin", "cabin=A"], "already"),
        (vec!["create_cabin", "cabin=../B"], "file name"),
        (vec!["get_cabin", "cabin=../A"], "no cabin"),
        (vec!["get_cabin", "cabin=B"], "there are [\"A\"]"),
        (vec!["get_cabin"], "missing field"),
        (
            vec!["add_furniture", "cabin=A", "kind=boat", "x=0", "y=0"],
            "boat",
        ),
        (
            vec!["update_part", "cabin=A", "id=2", r#"changes={"wdth":1}"#],
            "wdth",
        ),
        (
            vec![
                "update_part",
                "cabin=A",
                "id=2",
                r#"changes={"type":"loft"}"#,
            ],
            "type",
        ),
        (
            vec!["update_part", "cabin=A", "id=2", r#"changes={"width":-5}"#],
            "-5",
        ),
        (vec!["remove_part", "cabin=A", "id=999"], "999"),
        (vec!["set_building", "cabin=A", "width=1"], "width"),
        (vec!["set_building", "cabin=A", "hight=1"], "hight"),
        (vec!["fly"], "fly"),
    ] {
        let error = f.cli(&words).unwrap_err();
        assert!(error.contains(told), "{words:?}: {error}");
    }
    assert_eq!(std::fs::read(f.0.join("A.json")).unwrap(), before);
}

#[test]
fn undo_does_not_lose_changes_made_elsewhere() {
    let f = Folder::new("undo");
    f.cli(&["create_cabin", "cabin=A"]).unwrap();
    f.cli(&["set_building", "cabin=A", "width=6000"]).unwrap();
    let path = f.0.join("A.json");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("\"width\": 6000", "\"width\": 6100")).unwrap();
    assert!(
        f.cli(&["undo", "cabin=A"])
            .unwrap_err()
            .contains("elsewhere")
    );
}

#[test]
fn building_and_rules() {
    let f = Folder::new("rules");
    f.cli(&["create_cabin", "cabin=A", "from=example"]).unwrap();
    let done = f
        .cli(&[
            "set_building",
            "cabin=A",
            "width=7000",
            r#"roof={"pitch_deg":20}"#,
        ])
        .unwrap();
    assert_eq!(done["check"]["over_permit_limits"], true);
    assert_eq!(done["check"]["floor_area_m2"], 31.5);
    let roof = &f.cli(&["get_cabin", "cabin=A"]).unwrap()["building"]["roof"];
    // The rest of the roof stays as it was.
    assert_eq!(
        (&roof["pitch_deg"], &roof["overhang"]),
        (&json!(20.0), &json!(400))
    );
    let fi = f.cli(&["check_rules", "cabin=A"]).unwrap();
    let first = fi["findings"][0].clone();
    assert_eq!(first["severity"], "permit");
    assert!(
        first["message"]
            .as_str()
            .unwrap()
            .contains("rakentamislupa")
    );
    for entry in f.cli(&["rules_guide", "language=en"]).unwrap()["entries"]
        .as_array()
        .unwrap()
    {
        assert!(entry["url"].as_str().unwrap().starts_with("https://"));
    }
}

#[test]
fn many_at_once_lose_nothing() {
    let f = Folder::new("many");
    f.cli(&["create_cabin", "cabin=A"]).unwrap();
    std::thread::scope(|s| {
        for n in 0..8 {
            let f = &f;
            s.spawn(move || {
                let x = format!("x={}", 300 + n * 500);
                f.cli(&["add_furniture", "cabin=A", "kind=chair", &x, "y=300"])
                    .unwrap();
            });
        }
    });
    let parts = f.cli(&["get_cabin", "cabin=A"]).unwrap()["parts"].clone();
    assert_eq!(parts.as_array().unwrap().len(), 9);
}

struct Mcp {
    _program: Running,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
}

impl Mcp {
    fn new(f: &Folder) -> Self {
        let mut program = f
            .program()
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Self {
            to: program.stdin.take().unwrap(),
            from: BufReader::new(program.stdout.take().unwrap()),
            _program: Running(program),
        }
    }
    fn send(&mut self, message: Value) {
        writeln!(self.to, "{message}").unwrap();
    }
    fn ask(&mut self, id: u32, method: &str, params: Value) -> Value {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }
}

fn use_over_mcp(mcp: &mut Mcp, meta: Value) {
    let with = |mut params: Value| {
        if !meta.is_null() {
            params["_meta"] = meta.clone();
        }
        params
    };
    let listed = mcp.ask(10, "tools/list", with(json!({})));
    let tools = listed["result"]["tools"].as_array().unwrap().clone();
    assert!(tools.len() >= 13);
    for tool in &tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
    }
    let made = mcp.ask(
        11,
        "tools/call",
        with(json!({ "name": "create_cabin", "arguments": { "cabin": "Mökki" } })),
    );
    assert_eq!(made["result"]["isError"], false, "{made}");
    assert_eq!(made["result"]["structuredContent"]["cabin"], "Mökki");
    let wall = json!({ "name": "add_opening", "arguments": {
        "cabin": "Mökki", "kind": "window", "wall": "north", "offset": 1000 } });
    let added = mcp.ask(12, "tools/call", with(wall));
    assert!(added["result"]["structuredContent"]["id"].is_number());
    let bad = json!({ "name": "get_cabin", "arguments": { "cabin": "?" } });
    let bad = mcp.ask(13, "tools/call", with(bad));
    assert_eq!(bad["result"]["isError"], true, "{bad}");
    let unknown = mcp.ask(14, "tools/call", with(json!({ "name": "fly" })));
    assert_eq!(unknown["error"]["code"], -32602, "{unknown}");
}

#[test]
fn mcp_with_a_handshake() {
    for version in ["2024-11-05", "2025-06-18", "2025-11-25"] {
        let f = Folder::new(&format!("mcp-{version}"));
        let mut mcp = Mcp::new(&f);
        let hello = mcp.ask(
            1,
            "initialize",
            json!({
                "protocolVersion": version,
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" },
            }),
        );
        assert_eq!(hello["result"]["protocolVersion"], version);
        assert_eq!(hello["result"]["serverInfo"]["name"], "cabindesign");
        assert!(hello["result"]["instructions"].is_string());
        mcp.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        use_over_mcp(&mut mcp, Value::Null);
    }
}

#[test]
fn mcp_without_a_handshake() {
    let f = Folder::new("mcp-2026");
    let mut mcp = Mcp::new(&f);
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    use_over_mcp(&mut mcp, meta);
}

struct Http {
    _program: Running,
    address: String,
}

impl Http {
    fn new(f: &Folder) -> Self {
        let mut program = f
            .program()
            .args(["http", "--port", "0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(program.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        Self {
            address: line.trim().strip_prefix("http://").unwrap().to_owned(),
            _program: Running(program),
        }
    }
    fn send(&self, request: &str, headers: &[(&str, &str)], body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        let mut text = format!("{request} HTTP/1.1\r\nConnection: close\r\n");
        if !headers.iter().any(|h| h.0 == "Host") {
            text += &format!("Host: {}\r\n", self.address);
        }
        for (name, value) in headers {
            text += &format!("{name}: {value}\r\n");
        }
        text += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
        stream.write_all(text.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }
}

#[test]
fn http_does_the_same() {
    let f = Folder::new("http");
    let http = Http::new(&f);
    let json_type = ("Content-Type", "application/json");
    let post = |tool: &str, body: Value| {
        http.send(
            &format!("POST /tools/{tool}"),
            &[json_type],
            &body.to_string(),
        )
    };
    assert_eq!(post("create_cabin", json!({ "cabin": "Mökki" })).0, 200);
    let loft = json!({ "cabin": "Mökki", "x": 200, "y": 200, "width": 1800, "depth": 4100, "level": 2300 });
    let (status, added) = post("add_loft", loft);
    assert_eq!(status, 200, "{added}");
    let seen = f.cli(&["get_cabin", "cabin=Mökki"]).unwrap();
    assert_eq!(part(&seen, &added["id"])["railing"], 900);
    assert_eq!(post("list_cabins", json!({})).1["cabins"], json!(["Mökki"]));

    let (status, error) = post("get_cabin", json!({ "cabin": "?" }));
    assert!(status == 400 && error["error"].is_string());
    assert_eq!(post("fly", json!({})).0, 404);

    let (status, index) = http.send("GET /", &[], "");
    assert!(status == 200 && index["tools"].as_array().unwrap().len() >= 13);
    let (status, api) = http.send("GET /openapi.json", &[], "");
    assert_eq!(status, 200);
    let text = api.to_string();
    assert!(!text.contains("$ref") && text.contains("tatami_platform"));
}

#[test]
fn http_keeps_web_pages_out() {
    let f = Folder::new("guard");
    let http = Http::new(&f);
    let body = r#"{"cabin":"X"}"#;
    let json_type = ("Content-Type", "application/json");
    for (headers, status) in [
        (vec![json_type, ("Origin", "https://evil.example")], 403),
        (vec![json_type, ("Origin", "null")], 403),
        (
            vec![json_type, ("Origin", "http://localhost.evil.example")],
            403,
        ),
        (vec![json_type, ("Host", "evil.example")], 403),
        (
            vec![json_type, ("Host", "localhost.evil.example:7878")],
            403,
        ),
        (vec![("Content-Type", "text/plain")], 415),
        (vec![], 415),
    ] {
        let got = http.send("POST /tools/create_cabin", &headers, body);
        assert_eq!(got.0, status, "{headers:?}");
    }
    assert_eq!(f.cli(&["list_cabins"]).unwrap()["cabins"], json!([]));
}
