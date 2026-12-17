use std::fs;

fn runtime_version() -> &'static str {
    env!("CARGO_PKG_VERSION").rsplit_once('.').unwrap().0
}

#[test]
fn preserves_manifests_and_configures_the_workspace_root() {
    let dir = std::env::temp_dir().join(format!("v-escape-workspace-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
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
        crate::generate(&member).unwrap();
        fs::read_to_string(&cargo).unwrap()
    };

    let workspace = "[workspace]\nmembers = ['crates/*'] # members\n";
    // A package between the member and the root is not itself a workspace.
    fs::write(dir.join("crates/Cargo.toml"), "[package]\nname = 'other'\n").unwrap();
    fs::write(&cargo, original).unwrap();
    fs::write(&root, "[workspace]\nmembers = ['[']\n").unwrap();
    assert!(
        crate::generate(&member)
            .unwrap_err()
            .downcast_ref::<glob::PatternError>()
            .is_some()
    );
    assert_eq!(fs::read_to_string(&cargo).unwrap(), original);
    fs::write(&root, workspace).unwrap();
    let generated = run();
    assert!(generated.starts_with(original.split("[dependencies]").next().unwrap()));
    assert!(generated.contains(r#"other = { version = "2", optional = true } # keep inline"#));
    assert!(generated.contains("default = [\"custom\"]\ncustom = [\"dep:other\"]"));
    assert!(generated.contains(r#"fmt = ["custom", "v_escape-base/fmt"] # keep this feature"#));
    assert!(!generated.contains("[workspace]"));
    assert_eq!(
        fs::read_to_string(&root).unwrap(),
        format!(
            "{workspace}\n[workspace.dependencies]\nv_escape-base = \"{}\"\n",
            runtime_version()
        )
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
    assert!(standalone.contains(&format!(
        "[workspace]\n\n[workspace.dependencies]\nv_escape-base = \"{}\"",
        runtime_version()
    )));
    assert_eq!(run(), standalone);
    assert_eq!(fs::read_to_string(&root).unwrap(), excluded);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn respects_explicit_workspace_and_direct_dependencies() {
    let dir = std::env::temp_dir().join(format!("v-escape-explicit-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let member = dir.join("sample");
    fs::create_dir_all(member.join("src")).unwrap();
    fs::write(member.join("src/_lib.rs"), r#"new!(60 -> "&lt;");"#).unwrap();
    let cargo = member.join("Cargo.toml");
    let root = dir.join("Cargo.toml");
    let package = "[package]\r\nname = 'sample'\r\nworkspace = '..'\r\n";
    fs::write(&cargo, package).unwrap();
    fs::write(&root, "[package]\nname = 'parent'\n").unwrap();
    let err = crate::generate(&member).unwrap_err();
    assert!(err.to_string().contains("Missing [workspace]"));
    assert_eq!(fs::read_to_string(&cargo).unwrap(), package);

    fs::write(&root, "[workspace]\r\nmembers = ['sample']\r\n").unwrap();
    crate::generate(&member).unwrap();
    let generated = fs::read_to_string(&cargo).unwrap();
    assert!(generated.starts_with(package));
    assert!(!generated.replace("\r\n", "").contains('\n'));
    let workspace = fs::read_to_string(&root).unwrap();
    assert!(workspace.ends_with(&format!(
        "[workspace.dependencies]\r\nv_escape-base = \"{}\"\r\n",
        runtime_version()
    )));

    let direct =
        "[package]\nname = 'sample'\n[dependencies]\nv_escape-base = { path = '../runtime' }\n";
    fs::write(&cargo, direct).unwrap();
    fs::write(&root, "[workspace]\n").unwrap();
    crate::generate(&member).unwrap();
    let generated = fs::read_to_string(&cargo).unwrap();
    assert!(generated.contains("v_escape-base = { path = '../runtime' }"));
    assert!(!generated.contains("[workspace]"));
    assert_eq!(fs::read_to_string(&root).unwrap(), "[workspace]\n");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_member_directory_stops_workspace_discovery() {
    let dir = std::env::temp_dir().join(format!("v-escape-removed-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let cargo = dir.join("Cargo.toml");
    fs::write(&cargo, "[package]\nname = 'sample'\n").unwrap();
    let mut manifest = crate::manifest::Manifest::read(cargo).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    let error = manifest.configure().err().expect("member no longer exists");
    assert_eq!(
        error.downcast_ref::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
}
