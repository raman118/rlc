//! Embed the application icon in Windows shell/CLI binaries without an extra crate.
fn main() {
    println!("cargo:rerun-if-changed=../../packaging/assets/rlc.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let icon = std::path::Path::new("../../packaging/assets/rlc.ico")
        .canonicalize()
        .unwrap();
    let resource = output.join("rlc.rc");
    std::fs::write(
        &resource,
        format!(
            "1 ICON \"{}\"\n",
            icon.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    let gnu = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let object = output.join(if gnu { "rlc-icon.o" } else { "rlc-icon.res" });
    let mut command = std::process::Command::new(if gnu { "windres" } else { "rc.exe" });
    if gnu {
        command
            .arg("-i")
            .arg(&resource)
            .arg("-o")
            .arg(&object)
            .arg("--output-format=coff");
    } else {
        command
            .arg("/nologo")
            .arg(format!("/fo{}", object.display()))
            .arg(&resource);
    }
    assert!(
        command
            .status()
            .expect("Windows resource compiler is required")
            .success(),
        "resource compiler failed"
    );
    for binary in ["rlc", "rlc-launcher"] {
        println!("cargo:rustc-link-arg-bin={binary}={}", object.display());
    }
}
