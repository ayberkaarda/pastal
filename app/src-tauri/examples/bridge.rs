//! Serves the real commands to a browser on this computer, for the browser
//! tests. The application itself does not contain it.
//!
//! Every test names its own workspace, which starts without orders:
//!
//! - `POST /<workspace>/invoke/<command>` calls a command with JSON arguments.
//! - `GET /<workspace>/events/<n>` waits for the events after the first `n`.
//! - `POST /<workspace>/choose/<file>` sets the file that the next
//!   `import_dxf` returns instead of asking with a dialog.
//! - `POST /<workspace>/save/<file>` sets the name under which the next export
//!   is saved in the workspace instead of asking with a dialog.
//! - `GET /<workspace>/saved/<file>` returns such a file in Base64.
//! - `POST /<workspace>/drop/<file>` drops a file on the window.
//!
//! Files are names from `fixtures/dxf`.
#![allow(clippy::expect_used)]

use std::{
    collections::BTreeMap,
    error::Error,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    thread,
    time::Duration,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use pastal_app::{desk::Desk, with_commands};
use serde_json::{Value, json};
use tauri::{
    Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody, InvokeResponseBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

const ADDRESS: &str = "127.0.0.1:4174";
const PAGE: &str = "http://localhost:4173";
/// Where the pages of the application come from. Commands from elsewhere are
/// refused.
const LOCAL: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};
const MAX_BODY: usize = 1 << 20;

type Events = Arc<(Mutex<Vec<Value>>, Condvar)>;

struct Workspace {
    window: WebviewWindow<MockRuntime>,
    desk: Desk,
    events: Events,
    chosen: Mutex<Option<PathBuf>>,
    target: Mutex<Option<PathBuf>>,
    folder: PathBuf,
}

impl Workspace {
    fn new(name: &str) -> Result<Self, Box<dyn Error>> {
        let folder = std::env::temp_dir()
            .join(format!("pastal-bridge-{}", std::process::id()))
            .join(name);
        let events = Events::default();
        let sink = Arc::clone(&events);
        let desk = Desk::new(&folder, move |event| {
            if let Ok((name, payload)) = event.to_message() {
                let (list, changed) = &*sink;
                let mut list = list.lock().expect("no thread panics here");
                list.push(json!({ "event": name, "payload": payload }));
                changed.notify_all();
            }
        });
        desk.start_autosave();
        let app = with_commands(mock_builder()).build(mock_context(noop_assets()))?;
        app.manage(desk.clone());
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        // The window needs its application until the process ends.
        Box::leak(Box::new(app));
        Ok(Self {
            window,
            desk,
            events,
            chosen: Mutex::default(),
            target: Mutex::default(),
            folder,
        })
    }

    fn invoke(&self, command: &str, arguments: Value) -> Result<Value, Value> {
        if command == "import_dxf" {
            let chosen = self.chosen.lock().expect("no thread panics here").take();
            return match chosen {
                Some(path) => self
                    .desk
                    .import(&path)
                    .map(|r| json!(r))
                    .map_err(|e| json!(e)),
                None => Ok(json!({ "kind": "cancelled" })),
            };
        }
        if command == "export_marker" || command == "export_report" {
            let target = self.target.lock().expect("no thread panics here").take();
            return target.map_or(Ok(Value::Null), |path| {
                self.export(command, &path, arguments)
            });
        }
        let request = InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: LOCAL.parse().expect("the address is valid"),
            body: InvokeBody::Json(arguments),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        match get_ipc_response(&self.window, request)? {
            InvokeResponseBody::Json(text) => {
                serde_json::from_str(&text).map_err(|e| json!(e.to_string()))
            }
            InvokeResponseBody::Raw(_) => Err(json!("no command returns bytes")),
        }
    }

    /// What the export commands do after their dialog.
    fn export(&self, command: &str, path: &Path, arguments: Value) -> Result<Value, Value> {
        let saved = if command == "export_marker" {
            self.desk.output_extension().map_err(|e| json!(e))?;
            self.desk.save_output(path)
        } else {
            let mut arguments = arguments;
            let text = |e: serde_json::Error| json!(e.to_string());
            let report = serde_json::from_value(arguments["report"].take()).map_err(text)?;
            let format = serde_json::from_value(arguments["format"].take()).map_err(text)?;
            self.desk.save_report(path, report, format)
        };
        saved.map(|file| json!(file)).map_err(|e| json!(e))
    }

    fn events_after(&self, count: usize) -> Value {
        let (list, changed) = &*self.events;
        let list = list.lock().expect("no thread panics here");
        let (list, _) = changed
            .wait_timeout_while(list, Duration::from_secs(20), |list| list.len() <= count)
            .expect("no thread panics here");
        json!(list.get(count..).unwrap_or_default())
    }
}

#[derive(Default)]
struct Bridge {
    workspaces: Mutex<BTreeMap<String, Arc<Workspace>>>,
}

impl Bridge {
    fn workspace(&self, name: &str) -> Result<Arc<Workspace>, Value> {
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(json!("a workspace needs a simple name"));
        }
        let mut workspaces = self.workspaces.lock().expect("no thread panics here");
        if let Some(workspace) = workspaces.get(name) {
            return Ok(Arc::clone(workspace));
        }
        let workspace = Workspace::new(name).map_err(|e| json!(e.to_string()))?;
        let workspace = Arc::new(workspace);
        workspaces.insert(name.to_owned(), Arc::clone(&workspace));
        Ok(workspace)
    }

    fn answer(&self, path: &str, body: &[u8]) -> Result<Value, Value> {
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let [workspace, action, name] = parts.as_slice() else {
            return if path == "/" {
                Ok(json!("ready"))
            } else {
                Err(json!("unknown address"))
            };
        };
        let workspace = self.workspace(workspace)?;
        match *action {
            "invoke" => {
                let arguments = if body.is_empty() {
                    Ok(json!({}))
                } else {
                    serde_json::from_slice(body)
                };
                workspace.invoke(name, arguments.map_err(|e| json!(e.to_string()))?)
            }
            "events" => {
                Ok(workspace.events_after(name.parse().map_err(|_| json!("not a number"))?))
            }
            "choose" => {
                *workspace.chosen.lock().expect("no thread panics here") = Some(fixture(name)?);
                Ok(Value::Null)
            }
            "save" => {
                let path = workspace.folder.join(simple(name)?);
                *workspace.target.lock().expect("no thread panics here") = Some(path);
                Ok(Value::Null)
            }
            "saved" => {
                let content = std::fs::read(workspace.folder.join(simple(name)?));
                let content = content.map_err(|e| json!(e.to_string()))?;
                Ok(json!(BASE64_STANDARD.encode(content)))
            }
            "drop" => {
                workspace.desk.drop_file(fixture(name)?);
                Ok(Value::Null)
            }
            _ => Err(json!("unknown address")),
        }
    }
}

fn simple(name: &str) -> Result<&str, Value> {
    if name.contains(['/', '\\', ':']) || name.starts_with('.') {
        return Err(json!("only names of files"));
    }
    Ok(name)
}

fn fixture(name: &str) -> Result<PathBuf, Value> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/dxf")
        .join(simple(name)?))
}

fn serve(bridge: &Bridge, stream: TcpStream) -> Result<(), Box<dyn Error>> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let (method, path) = (
        words.next().unwrap_or_default(),
        words.next().unwrap_or("/"),
    );
    let (method, path) = (method.to_owned(), path.to_owned());
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let Some((name, value)) = header.trim_end().split_once(':') else {
            break;
        };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse()?;
        }
    }
    if length > MAX_BODY {
        return Err("the request is too large".into());
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (status, answer) = match method.as_str() {
        "OPTIONS" => ("204 No Content", String::new()),
        _ => match bridge.answer(&path, &body) {
            Ok(value) => ("200 OK", value.to_string()),
            Err(error) => ("400 Bad Request", error.to_string()),
        },
    };
    write!(
        reader.get_mut(),
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Access-Control-Allow-Origin: {PAGE}\r\nAccess-Control-Allow-Headers: content-type\r\n\
         Connection: close\r\n\r\n{answer}",
        answer.len()
    )?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind(ADDRESS)?;
    let bridge = Arc::new(Bridge::default());
    println!("the commands are served on http://{ADDRESS}");
    for stream in listener.incoming() {
        let (bridge, stream) = (Arc::clone(&bridge), stream?);
        thread::spawn(move || {
            if let Err(error) = serve(&bridge, stream) {
                eprintln!("{error}");
            }
        });
    }
    Ok(())
}
