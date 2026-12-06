use std::collections::HashMap;
use std::fs;

use brain_scanner::scan;
use sha2::{Digest, Sha256};
use tempfile::tempdir;

fn write(root: &std::path::Path, path: &str, content: &str) {
    let target = root.join(path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(target, content).unwrap();
}

fn hash(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn scans_languages_symbols_and_ignores() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    write(
        root,
        "src/lib.rs",
        r#"use std::fmt;
pub struct Widget { name: String }
pub enum Color { Red }
pub trait Draw { fn draw(&self); }
impl Widget { pub fn new() -> Self { Self { name: String::new() } } }
pub fn hello() {}
"#,
    );
    write(
        root,
        "web/app.ts",
        r#"import { x } from "./x";
export class Service { run() {} }
export function boot() {}
export interface Options { name: string }
"#,
    );
    write(
        root,
        "py/app.py",
        r#"import os
class Engine:
    def start(self):
        pass
def main():
    pass
"#,
    );
    write(
        root,
        "go/main.go",
        r#"package main
import "fmt"
type Config struct { Name string }
func main() {}
func (c Config) Show() {}
"#,
    );
    write(root, "README.md", "# Demo\n\nTexto de ejemplo.");
    write(
        root,
        "secret.rs",
        "const API_KEY: &str = \"super-secret-value\";\npub fn visible() {}\n",
    );
    write(root, "known.rs", "pub fn known() {}\n");
    write(root, "ignored.rs", "pub fn ignored() {}\n");
    write(root, ".gitignore", "ignored.rs\n");
    fs::create_dir_all(root.join("secret_dir")).unwrap();
    write(root, "secret_dir/x.rs", "pub fn hidden() {}\n");
    write(root, ".brain/ignore", "secret_dir/\n");
    fs::write(root.join("binary.bin"), b"\0\0fn nope").unwrap();

    let mut known = HashMap::new();
    known.insert("known.rs".to_string(), hash("pub fn known() {}\n"));

    let output = scan(root, &known).unwrap();
    let paths: Vec<&str> = output.files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&"src/lib.rs"));
    assert!(paths.contains(&"web/app.ts"));
    assert!(paths.contains(&"py/app.py"));
    assert!(paths.contains(&"go/main.go"));
    assert!(paths.contains(&"README.md"));
    assert!(!paths.contains(&"ignored.rs"));
    assert!(!paths.contains(&"secret_dir/x.rs"));
    assert!(!paths.contains(&"binary.bin"));

    let rust = output
        .files
        .iter()
        .find(|file| file.path == "src/lib.rs")
        .unwrap();
    assert!(
        rust.symbols
            .iter()
            .any(|symbol| symbol.name == "hello" && symbol.kind == "function")
    );
    assert!(
        rust.symbols
            .iter()
            .any(|symbol| symbol.name == "Widget" && symbol.kind == "struct")
    );
    assert!(rust.symbols.iter().any(|symbol| symbol.kind == "impl"));
    assert!(
        rust.symbols
            .iter()
            .any(|symbol| symbol.name == "new" && symbol.kind == "function")
    );
    assert!(rust.symbols.iter().any(|symbol| symbol.kind == "import"));
    assert!(!rust.chunks.is_empty());

    let ts = output
        .files
        .iter()
        .find(|file| file.path == "web/app.ts")
        .unwrap();
    assert!(
        ts.symbols
            .iter()
            .any(|symbol| symbol.name == "Service" && symbol.kind == "class")
    );
    assert!(
        ts.symbols
            .iter()
            .any(|symbol| symbol.name == "run" && symbol.kind == "method")
    );
    assert!(
        ts.symbols
            .iter()
            .any(|symbol| symbol.name == "boot" && symbol.kind == "function")
    );
    assert!(
        ts.symbols
            .iter()
            .any(|symbol| symbol.name == "Options" && symbol.kind == "interface")
    );

    let py = output
        .files
        .iter()
        .find(|file| file.path == "py/app.py")
        .unwrap();
    assert!(
        py.symbols
            .iter()
            .any(|symbol| symbol.name == "Engine" && symbol.kind == "class")
    );
    assert!(
        py.symbols
            .iter()
            .any(|symbol| symbol.name == "start" && symbol.kind == "function")
    );
    assert!(
        py.symbols
            .iter()
            .any(|symbol| symbol.name == "main" && symbol.kind == "function")
    );

    let go = output
        .files
        .iter()
        .find(|file| file.path == "go/main.go")
        .unwrap();
    assert!(
        go.symbols
            .iter()
            .any(|symbol| symbol.name == "main" && symbol.kind == "function")
    );
    assert!(
        go.symbols
            .iter()
            .any(|symbol| symbol.name == "Show" && symbol.kind == "method")
    );
    assert!(
        go.symbols
            .iter()
            .any(|symbol| symbol.name == "Config" && symbol.kind == "type")
    );

    let secret = output
        .files
        .iter()
        .find(|file| file.path == "secret.rs")
        .unwrap();
    let content: String = secret
        .chunks
        .iter()
        .map(|chunk| chunk.content.as_str())
        .collect();
    assert!(!content.contains("super-secret-value"));
    assert!(content.contains("[REDACTED]"));
    assert!(secret.symbols.iter().any(|symbol| symbol.name == "visible"));

    let known = output
        .files
        .iter()
        .find(|file| file.path == "known.rs")
        .unwrap();
    assert!(known.unchanged);
    assert!(known.symbols.is_empty());
}
