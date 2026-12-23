//! The application has no network access. These tests fail when a change to the
//! configuration would open it.

use std::{error::Error, fs, path::Path};

use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

fn read(path: &str) -> Result<Value, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

#[test]
fn content_security_policy_names_no_remote_origin() -> TestResult {
    let config = read("tauri.conf.json")?;
    let csp = config["app"]["security"]["csp"]
        .as_object()
        .ok_or("the content security policy is missing")?;
    assert_eq!(csp.get("default-src"), Some(&Value::from("'self'")));

    for (directive, sources) in csp {
        let sources = sources.as_str().ok_or("a directive is not a string")?;
        for source in sources.split_whitespace() {
            assert!(
                matches!(
                    source,
                    "'self'" | "'none'" | "ipc:" | "http://ipc.localhost"
                ),
                "{directive} allows {source}"
            );
        }
    }
    Ok(())
}

#[test]
fn the_window_has_only_the_reviewed_permissions() -> TestResult {
    let files: Vec<_> =
        fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities"))?.collect();
    assert_eq!(files.len(), 1, "a new capability file needs a review");

    let capability = read("capabilities/main.json")?;
    assert!(capability.get("remote").is_none());
    assert_eq!(
        capability["permissions"],
        serde_json::json!(["core:event:allow-listen", "core:event:allow-unlisten"])
    );
    Ok(())
}
