use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rustc-check-cfg=cfg(horizon_addons)");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut bytes = vec![0u8, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    bytes.extend((40u32 + 64 * 64 * 4 + 512).to_le_bytes());
    bytes.extend(22u32.to_le_bytes());
    for n in [40u32, 64, 128, 0x200001, 0, 16384, 0, 0, 0, 0] {
        bytes.extend(n.to_le_bytes())
    }
    for y in (0..64i32).rev() {
        for x in 0..64i32 {
            let dx = (x - 32).abs();
            let dy = (y - 32).abs();
            let r = dx * dx + (y - 34) * (y - 34);
            let px = if (dx - 16).max(0).pow(2) + (dy - 16).max(0).pow(2) > 240 {
                [0, 0, 0, 0]
            } else if y <= 30 && r < 262 {
                [211, 238, 93, 255]
            } else if (34..=37).contains(&y) && dx < 24
                || (41..=43).contains(&y) && dx < 15
                || (47..=49).contains(&y) && dx < 9
            {
                [253, 185, 101, 255]
            } else {
                [45, 28, 17, 255]
            };
            bytes.extend(px)
        }
    }
    bytes.extend([0; 512]);
    fs::write(out.join("horizon.ico"), bytes).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let rc = format!(
        r#"1 ICON "horizon.ico"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "ProductName", "Horizon Standard\0"
   VALUE "ProductVersion", "{version}\0"
   VALUE "FileDescription", "Horizon Standard\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "LegalCopyright", "Horizon Standard contributors\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
    );
    fs::write(out.join("app.rc"), rc).unwrap();
    if env::var("TARGET").unwrap().ends_with("windows-gnu") {
        assert!(Command::new("windres")
            .current_dir(&out)
            .args(["app.rc", "-O", "coff", "-o", "icon.o"])
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={}", out.join("icon.o").display())
    }
}
