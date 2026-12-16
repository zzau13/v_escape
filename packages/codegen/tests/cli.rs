use std::{fs, path::Path, process::Command};

#[test]
#[cfg_attr(target_family = "wasm", ignore = "WASI cannot spawn the generator")]
fn generate_crate() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("escape-{}", std::process::id()));
    let run = |error: &str| {
        let result = Command::new(env!("CARGO_BIN_EXE_v_escape_codegen"))
            .arg("-i")
            .arg(&dir)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.success(), error.is_empty(), "{stderr}");
        assert!(stderr.contains(error), "{stderr}");
    };
    run("input_dir should be a directory");
    fs::create_dir(&dir).unwrap();
    run("Failed to read Cargo.toml");
    let cargo = dir.join("Cargo.toml");
    for (manifest, error) in [
        ("[", "Failed to parse Cargo.toml"),
        ("", "Expected a package section"),
        ("package=1", "Expected a table for package"),
        ("[package]", "Expected a name in package"),
        ("[package]\nname=1", "Expected a name as str"),
        (
            "dependencies=1\n[package]",
            "Expected a table for dependencies",
        ),
    ] {
        fs::write(&cargo, manifest).unwrap();
        run(error);
    }

    fs::write(&cargo, "[package]\nname='sample'").unwrap();
    fs::create_dir(dir.join("src")).unwrap();
    let template = dir.join("src/_lib.rs");
    fs::write(&template, "(").unwrap();
    run("Failed to parse template source");
    fs::write(&template, r#"new!(128 -> "bad");"#).unwrap();
    run("Only accept ASCII characters");
    fs::write(
        template,
        r#"new!(0 -> "nul", 96 -> "tick", 124 -> "a|`", 65 -> "A");"#,
    )
    .unwrap();
    run("");
    let read = || {
        ["Cargo.toml", "src/lib.rs", "tests/lib.rs"]
            .map(|file| fs::read_to_string(dir.join(file)).unwrap())
    };
    let generated = read();
    assert!(generated[0].contains("v_escape-base"));
    assert!(generated[1].contains(r#"| `0x7C` | `\|` | `a\|'` |"#));
    assert!(generated[2].contains("sample::escape_bytes"));
    run("");
    assert_eq!(read(), generated);
    fs::remove_dir_all(dir).unwrap();
}
