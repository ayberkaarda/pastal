#![no_main]
//! Damages a project file and opens it. The program may refuse it, but it must
//! not stop. Every four bytes of the input change one byte of the file.

use std::{fs, path::PathBuf, sync::LazyLock};

use libfuzzer_sys::fuzz_target;
use pastal_project::{Created, Library, view::Quantities};

struct Sample {
    library: Library,
    path: PathBuf,
    id: String,
    content: Vec<u8>,
}

static SAMPLE: LazyLock<Sample> = LazyLock::new(|| {
    let folder = std::env::temp_dir().join(format!("pastal-fuzz-{}", std::process::id()));
    let library = Library::open(&folder).expect("the folder can be used");
    let pattern = include_bytes!("../../fixtures/dxf/shirt-five-sizes.dxf");
    let created = library.create("shirt.dxf", pattern.to_vec(), None);
    let Ok(Created::Order(mut session)) = created else {
        panic!("the fixture is a pattern file");
    };
    let order = Quantities {
        size: "M".into(),
        colour: "Beyaz".into(),
        quantity: 10,
    };
    session.set_order(&[order]).expect("the order is valid");
    let id = session.id().to_owned();
    session.close().expect("the file can be written");
    let path = folder.join(&id).with_extension("pastal");
    let content = fs::read(&path).expect("the file exists");
    Sample {
        library,
        path,
        id,
        content,
    }
});

fuzz_target!(|bytes: &[u8]| {
    let mut content = SAMPLE.content.clone();
    for change in bytes.chunks_exact(4) {
        let at = usize::from(change[0]) << 16 | usize::from(change[1]) << 8 | usize::from(change[2]);
        let at = at % content.len();
        content[at] = change[3];
    }
    fs::write(&SAMPLE.path, content).expect("the file can be written");
    let _ = SAMPLE.library.orders();
    if let Ok(mut session) = SAMPLE.library.session(&SAMPLE.id) {
        let _ = session.view();
        let _ = session.report();
        let _ = session.save();
    }
});
