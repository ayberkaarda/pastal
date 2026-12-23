//! The files in `fixtures/dxf` are generated, so that everybody can see that
//! they contain no customer data.

use std::{env, fs, path::PathBuf};

use crate::{TestResult, defects::defects, shirt::shirt};

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dxf")
}

/// Run with `UPDATE_FIXTURES=1` to write the files again.
#[test]
fn committed_files_are_current() -> TestResult {
    let mut files = vec![(
        "shirt-five-sizes.dxf".to_owned(),
        shirt().write().into_bytes(),
    )];
    files.extend(
        defects()
            .into_iter()
            .map(|d| (format!("defect-{}.dxf", d.name), d.bytes)),
    );
    let update = env::var_os("UPDATE_FIXTURES").is_some();
    for (name, bytes) in &files {
        let path = folder().join(name);
        if update {
            fs::write(&path, bytes)?;
        }
        assert!(fs::read(&path)? == *bytes, "{name} is stale");
    }
    let committed = fs::read_dir(folder())?.count();
    assert_eq!(committed, files.len(), "there is an unknown file");
    Ok(())
}
