//! Build script for jumpzippy.
//!
//! Idempotently installs git hooks from scripts/ into .git/hooks/ on every
//! `cargo build`. The hooks enforce formatting and prevent direct pushes to main.
//!
//! With `--features ffi-anchor` it also compiles the vendored 7-Zip C branch
//! converters (`external/7zip/C`, git submodule) into a static library used
//! ONLY by `benches/ffi` and the oracle test. The library never calls it.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=scripts/pre-commit");
    println!("cargo:rerun-if-changed=scripts/pre-push");
    install_git_hooks();
    #[cfg(feature = "ffi-anchor")]
    ffi_anchor::build();
}

/// Upstream 7-Zip 26.x merged the old per-ISA `Arm.c`/`Armt.c`/`PPC.c`/
/// `IA64.c`/`SPARC.c` into `Bra.c` (IA-64 too; `BraIA64.c` is now an empty
/// TU kept for makefiles). These four files are every branch/delta
/// converter the jumpzippy transforms mirror.
#[cfg(feature = "ffi-anchor")]
mod ffi_anchor {
    const SOURCES: [&str; 4] = ["Bra.c", "Bra86.c", "BraIA64.c", "Delta.c"];

    /// The xz 5.6 simple-filter family is the second competitor the
    /// confidence audit benches against (see `benches/ffi/xz_shim.c`).
    /// Upstream keeps every converter static, so the shim includes the
    /// .c files directly and only the shim TU is compiled. The defines
    /// stand in for the generated config.h (C99 bool, 64-bit size_t,
    /// u64 print macros).
    const XZ_SHIM: &str = "benches/ffi/xz_shim.c";
    const XZ_FILES: [&str; 6] = [
        "x86.c",
        "arm.c",
        "armthumb.c",
        "powerpc.c",
        "sparc.c",
        "ia64.c",
    ];

    pub fn build() {
        build_7zip();
        build_xz();
    }

    fn build_7zip() {
        let dir = std::path::Path::new("external/7zip/C");
        if !dir.join("Bra.c").exists() {
            panic!(
                "feature `ffi-anchor` needs the 7-Zip submodule: \
                 git submodule update --init --depth 1 external/7zip"
            );
        }
        let mut b = cc::Build::new();
        b.include(dir)
            // Mirror upstream's own gcc build (CPP/7zip/7zip_gcc.mak: -O2).
            .opt_level(2)
            .warnings(false);
        for f in SOURCES {
            let p = dir.join(f);
            println!("cargo:rerun-if-changed={}", p.display());
            b.file(p);
        }
        b.compile("jz_7zip_bra");
    }

    fn build_xz() {
        let dir = std::path::Path::new("external/xz/src/liblzma/simple");
        if !dir.join("x86.c").exists() {
            panic!(
                "feature `ffi-anchor` needs the xz submodule: \
                 git submodule update --init --depth 1 external/xz"
            );
        }
        let mut b = cc::Build::new();
        b.file(XZ_SHIM)
            .include("external/xz/src/liblzma/simple")
            .include("external/xz/src/liblzma/common")
            .include("external/xz/src/liblzma/api")
            .include("external/xz/src/common")
            // sysdefs.h without a generated config.h.
            .define("HAVE_STDINT_H", "1")
            .define("HAVE_INTTYPES_H", "1")
            .define("HAVE_STDBOOL_H", "1")
            .define("HAVE__BOOL", "1")
            .define("SIZEOF_SIZE_T", "8")
            // Same -O2 as the 7-Zip anchor (upstream default).
            .opt_level(2)
            .warnings(false)
            .flag_if_supported("-w");
        println!("cargo:rerun-if-changed={XZ_SHIM}");
        for f in XZ_FILES {
            let p = dir.join(f);
            println!("cargo:rerun-if-changed={}", p.display());
        }
        println!("cargo:rerun-if-changed=external/xz/src/liblzma/simple/simple_private.h");
        println!("cargo:rerun-if-changed=external/xz/src/liblzma/simple/simple_coder.h");
        b.compile("jz_xz_simple");
    }
}

fn install_git_hooks() {
    let git = std::path::Path::new(".git");
    if !git.is_dir() {
        return; // missing or a file (git worktree)
    }
    install_hook("scripts/pre-commit", ".git/hooks/pre-commit");
    install_hook("scripts/pre-push", ".git/hooks/pre-push");
}

fn install_hook(src: &str, dst: &str) {
    let src = std::path::Path::new(src);
    let dst = std::path::Path::new(dst);

    if !src.exists() {
        return;
    }

    let needs_update = !dst.exists() || {
        let src_mtime = src.metadata().and_then(|m| m.modified()).ok();
        let dst_mtime = dst.metadata().and_then(|m| m.modified()).ok();
        src_mtime > dst_mtime
    };

    if needs_update {
        let content = std::fs::read(src).unwrap_or_else(|_| panic!("read {}", src.display()));
        std::fs::write(dst, &content).unwrap_or_else(|_| panic!("write {}", dst.display()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dst, std::fs::Permissions::from_mode(0o755))
                .unwrap_or_else(|_| panic!("chmod +x {}", dst.display()));
        }
    }
}
