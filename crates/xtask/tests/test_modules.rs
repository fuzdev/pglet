//! Every integration test file is compiled.
//!
//! A crate that sets `autotests = false` runs only the test targets its manifest names,
//! most of its files being modules of `tests/integration.rs`. A file that is neither a
//! target nor a module of one compiles nowhere, so its tests stop running and nothing
//! says so.

use std::fs;
use std::path::Path;

/// The modules `source` declares on lines of their own, but for one an attribute may
/// leave out or point at another file.
fn declared(source: &str) -> Vec<&str> {
    let mut previous = "";
    let mut names = Vec::new();
    for line in source.lines() {
        if let Some(name) = line
            .strip_prefix("mod ")
            .and_then(|rest| rest.strip_suffix(';'))
            && !previous.starts_with("#[")
        {
            names.push(name);
        }
        previous = line;
    }
    names
}

#[test]
fn every_test_file_is_a_target_or_a_module_of_one() {
    let mut checked = 0;
    let mut orphans = Vec::new();
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap() {
        let dir = entry.unwrap().path();
        let Ok(manifest) = fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        if !manifest.lines().any(|line| line == "autotests = false") {
            continue;
        }
        let targets: Vec<&str> = manifest
            .lines()
            .filter_map(|line| line.strip_prefix("path = \"tests/")?.strip_suffix(".rs\""))
            .collect();
        let roots: Vec<String> = targets
            .iter()
            .map(|target| fs::read_to_string(dir.join(format!("tests/{target}.rs"))).unwrap())
            .collect();
        let modules: Vec<&str> = roots.iter().flat_map(|root| declared(root)).collect();
        for entry in fs::read_dir(dir.join("tests")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "rs") && !path.join("mod.rs").is_file() {
                continue;
            }
            checked += 1;
            let stem = path.file_stem().unwrap().to_str().unwrap();
            if !targets.contains(&stem) && !modules.contains(&stem) {
                orphans.push(path.display().to_string());
            }
        }
    }
    assert!(
        checked > 0,
        "no crate sets `autotests = false`: this checks nothing"
    );
    assert!(
        orphans.is_empty(),
        "no test target is or declares these, so they never run:\n{}",
        orphans.join("\n")
    );
}

#[test]
fn a_module_behind_an_attribute_is_not_declared() {
    let source = "//! Docs.\n\nmod a;\n#[cfg(any())]\nmod b;\n// mod c;\nmod d;\n";
    assert_eq!(declared(source), ["a", "d"]);
}
