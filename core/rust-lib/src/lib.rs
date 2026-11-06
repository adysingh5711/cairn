//! Logos glue for Cairn. The trait below IS the module's API: the builder
//! derives the .lidl from it. M0-b keeps two methods to prove the build chain.

pub trait CairnCoreModule: Send + 'static {
    /// Returns `pong`.
    fn ping(&mut self) -> String;
    /// Returns the crate version, which equals `metadata.json`.
    fn version(&mut self) -> String;

    // RustModuleContext comes from the generated scaffold, so unit tests skip it.
    #[cfg(not(test))]
    fn on_context_ready(&mut self, _ctx: &RustModuleContext) {}
}

// The builder writes the scaffold here: install, RustModuleContext, modules(), emitters.
// It does not exist in a plain `cargo test`, which tests the impl below.
#[cfg(not(test))]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/generated/provider_gen.rs"));

#[derive(Default)]
struct Cairn;

impl CairnCoreModule for Cairn {
    fn ping(&mut self) -> String {
        "pong".into()
    }

    fn version(&mut self) -> String {
        env!("CARGO_PKG_VERSION").into()
    }
}

#[cfg(not(test))]
#[no_mangle]
pub extern "Rust" fn logos_module_install() {
    logos_install!(Cairn);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_and_version() {
        let mut c = Cairn;
        assert_eq!(c.ping(), "pong");
        assert_eq!(c.version(), "0.0.1");
    }
}
