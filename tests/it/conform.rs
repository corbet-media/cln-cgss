use std::path::Path;
use std::process::Command;

use cgs::middle::conform::{GeneratorRun, conform_generator};

use crate::common::temp_dir;

#[test]
fn conform_generator_passes_eight_to_twelve_ordinary_orders() {
    let bin = env!("CARGO_BIN_EXE_cgss");
    let orders_dir = Path::new("orders");
    let door_path = Path::new("tests/it/fixtures/door.json");

    let count = std::fs::read_dir(orders_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .count();
    assert!(
        (8..=12).contains(&count),
        "expected 8..=12 orders in orders/, found {count}"
    );

    // Run with an empty stand-in cai directory inside test temp storage: written orders leave cai/ untouched.
    let tmp = temp_dir("conform-cai");
    let cai_dir = tmp.join("cai");
    std::fs::create_dir_all(&cai_dir).unwrap();

    let findings = conform_generator(&GeneratorRun {
        program: Path::new(bin),
        orders: orders_dir,
        door: door_path,
        pieces: None,
        clients: None,
        campaigns: None,
        routes: None,
        cai: Some(&cai_dir),
        tools: None,
    })
    .unwrap();
    assert!(
        findings.is_empty(),
        "cgs conform --generator findings: {findings:#?}"
    );

    let out = Command::new(bin)
        .args([
            "conform",
            "--generator",
            bin,
            "--door",
            door_path.to_str().unwrap(),
            "--cai",
            cai_dir.to_str().unwrap(),
            orders_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cgss conform failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
