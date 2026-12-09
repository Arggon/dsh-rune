//! Generate the rune-i18n catalog from locales/ at build time.

fn main() -> std::io::Result<()> {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    rune_i18n::codegen::generate(std::path::Path::new("locales"), &out)
}
