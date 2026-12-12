// The default crypto provider that the launcher installs once at start; tests that start a hub install it themselves.
pub struct CryptoProvider;

impl CryptoProvider {
    // a provider that is already installed is no error
    pub fn install() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}
