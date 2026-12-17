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
            "dependencies=1\n[package]\nname='sample'",
            "Expected a table for dependencies",
        ),
    ] {
        fs::write(&cargo, manifest).unwrap();
        run(error);
    }

    fs::write(&cargo, "[package]\nname='sample-escape'").unwrap();
    fs::create_dir(dir.join("src")).unwrap();
    let template = dir.join("src/_lib.rs");
    fs::write(&template, "(").unwrap();
    run("Failed to parse template source");
    fs::write(&template, r#"new!(128 -> "bad");"#).unwrap();
    run("Only accept ASCII characters");
    fs::write(
        &template,
        r#"new!(0 -> "nul", 96 -> "tick", 124 -> "a|`", 65 -> "A");"#,
    )
    .unwrap();
    let run_here = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_v_escape_codegen"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    run_here(&[]);
    let read = || {
        [
            "Cargo.toml",
            "src/lib.rs",
            "tests/lib.rs",
            "fuzz/Cargo.toml",
            "fuzz/.gitignore",
            "fuzz/fuzz_targets/fuzz_target_1.rs",
        ]
        .map(|file| fs::read_to_string(dir.join(file)).unwrap())
    };
    let generated = read();
    assert!(generated[0].contains("v_escape-base"));
    assert!(generated[1].contains(r#"| `0x7C` | `\|` | `a\|'` |"#));
    assert!(generated[2].contains("sample_escape::escape_bytes"));
    let manifest: toml_edit::DocumentMut = generated[3].parse().unwrap();
    assert_eq!(
        manifest["dependencies"]["sample-escape"]["path"].as_str(),
        Some("..")
    );
    assert_eq!(manifest["bin"][0]["name"].as_str(), Some("fuzz_target_1"));
    assert!(generated[4].contains("corpus"));
    assert!(generated[5].contains("use sample_escape::"));
    assert!(generated[5].contains("tick"));
    run_here(&["-i", "."]);
    assert_eq!(read(), generated);

    // A changed template should refresh the target without resetting local settings.
    let custom = format!("{}\n# local settings\n", generated[3]);
    fs::write(dir.join("fuzz/Cargo.toml"), &custom).unwrap();
    fs::write(dir.join("fuzz/.gitignore"), "custom\n").unwrap();
    fs::write(template, r#"new!(60 -> "&lt;");"#).unwrap();
    run("");
    let updated = read();
    assert_eq!(updated[3], custom);
    assert_eq!(updated[4], "custom\n");
    assert!(updated[5].contains("&lt;"));
    assert!(!updated[5].contains("tick"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg_attr(target_family = "wasm", ignore = "WASI cannot spawn the generator")]
fn preserves_manifests_and_configures_the_workspace_root() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("workspace-{}", std::process::id()));
    let member = dir.join("crates/sample");
    fs::create_dir_all(member.join("src")).unwrap();
    fs::write(member.join("src/_lib.rs"), r#"new!(60 -> "&lt;");"#).unwrap();
    let cargo = member.join("Cargo.toml");
    let root = dir.join("Cargo.toml");
    let original = r#"# Keep this file readable
[package]
name   = 'sample' # custom spacing
version = "0.1.0"

[package.metadata.custom]
key = 'value'

[dependencies]
other = { version = "2", optional = true } # keep inline

[features]
default = ["custom"]
custom = ["dep:other"]
fmt = ["custom"] # keep this feature
"#;
    let run = || {
        let result = Command::new(env!("CARGO_BIN_EXE_v_escape_codegen"))
            .current_dir(&member)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        fs::read_to_string(&cargo).unwrap()
    };

    let workspace = "[workspace]\nmembers = ['crates/*'] # members\n";
    fs::write(&root, workspace).unwrap();
    fs::write(&cargo, original).unwrap();
    let generated = run();
    assert!(generated.starts_with(original.split("[dependencies]").next().unwrap()));
    assert!(generated.contains(r#"other = { version = "2", optional = true } # keep inline"#));
    assert!(generated.contains("default = [\"custom\"]\ncustom = [\"dep:other\"]"));
    assert!(generated.contains(r#"fmt = ["custom", "v_escape-base/fmt"] # keep this feature"#));
    assert!(!generated.contains("[workspace]"));
    assert_eq!(
        fs::read_to_string(&root).unwrap(),
        format!("{workspace}\n[workspace.dependencies]\nv_escape-base = \"1\"\n")
    );
    assert_eq!(run(), generated);

    let custom = format!(
        "{workspace}\n[workspace.dependencies]\nv_escape-base = {{ path = 'runtime' }} # local\n"
    );
    fs::write(&root, &custom).unwrap();
    assert_eq!(run(), generated);
    assert_eq!(fs::read_to_string(&root).unwrap(), custom);

    let excluded = format!("{workspace}exclude = ['crates/sample']\n");
    fs::write(&root, &excluded).unwrap();
    fs::write(&cargo, original).unwrap();
    let standalone = run();
    assert!(standalone.contains("[workspace]\n\n[workspace.dependencies]\nv_escape-base = \"1\""));
    assert_eq!(run(), standalone);
    assert_eq!(fs::read_to_string(&root).unwrap(), excluded);
    fs::remove_dir_all(dir).unwrap();
}
