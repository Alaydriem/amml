// The default crypto provider for the http clients of the tests. A workspace build can turn on a reqwest feature that
// needs one, so every test that builds a client or starts a node installs it first.
pub struct CryptoProvider;

impl CryptoProvider {
    // a provider that is already installed is no error
    pub fn install() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    // a reqwest client with the provider installed
    pub fn client() -> reqwest::Client {
        Self::install();
        reqwest::Client::new()
    }
}
