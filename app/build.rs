fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=Info.plist");
        println!("cargo:rustc-link-arg=-Wl,-sectcreate,__TEXT,__info_plist,Info.plist");
        let out = std::env::var("OUT_DIR").unwrap();
        for name in ["mac", "map", "ink", "lock"] {
            let source = format!("src/{name}.m");
            let obj = format!("{out}/{name}.o");
            println!("cargo:rerun-if-changed={source}");
            assert!(
                std::process::Command::new("clang")
                    .args(["-fobjc-arc", "-fblocks", "-O2", "-c", &source, "-o", &obj])
                    .status()
                    .unwrap()
                    .success()
            );
            println!("cargo:rustc-link-arg={obj}");
        }
        for f in [
            "Cocoa",
            "AVFoundation",
            "IOKit",
            "ImageIO",
            "CoreText",
            "CoreGraphics",
            "MapKit",
            "CoreLocation",
        ] {
            println!("cargo:rustc-link-lib=framework={f}");
        }
    }
}
