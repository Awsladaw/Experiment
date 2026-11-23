use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let app_src = "../user/src/bin";
    let app_bin = PathBuf::from("../user/target/riscv64gc-unknown-none-elf/release");
    println!("cargo:rerun-if-changed={app_src}");

    let mut apps = Vec::new();
    for entry in fs::read_dir(app_src)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            apps.push(path.file_stem().unwrap().to_owned());
        }
    }
    apps.sort();
    assert!(!apps.is_empty(), "No user applications found");

    let mut asm = format!(
        ".section .data.apps\n.balign 8\n.global _num_app\n_num_app:\n.quad {}\n",
        apps.len()
    );

    for i in 0..apps.len() {
        asm.push_str(&format!(".quad app_{i}_start\n"));
    }
    asm.push_str(".quad app_data_end\n");

    for (i, app) in apps.iter().enumerate() {
        let bin = app_bin.join(app).with_extension("bin");
        println!("cargo:rerun-if-changed={}", bin.display());
        let bin = fs::canonicalize(bin)?;
        asm.push_str(&format!(
            ".global app_{i}_start\napp_{i}_start:\n.incbin \"{}\"\n",
            bin.display()
        ));
    }
    asm.push_str(".global app_data_end\napp_data_end:\n");

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("link_app.S"), asm)
}
