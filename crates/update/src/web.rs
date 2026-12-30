//! The program's use of the web: HTTPS requests that name Paxon NT and its version, and
//! nothing else.

use std::io::Read;
use std::sync::Once;
use std::time::Duration;

use ureq::typestate::WithoutBody;

/// Takes a piece of a file, with the length of the whole if the server tells.
pub type Take<'a> = dyn FnMut(&[u8], Option<u64>) -> Result<(), String> + 'a;

/// An HTTPS client.
pub struct Web(ureq::Agent);

impl Web {
    /// One that gives up after `timeout` in all.
    pub fn new(timeout: Duration) -> Web {
        // ureq leaves the choice of rustls' cryptography to the program.
        static PROVIDER: Once = Once::new();
        PROVIDER.call_once(|| {
            // ring needs no C toolchain beyond the one the workspace needs anyway (aws-lc-rs needs
            // CMake and NASM).
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .timeout_connect(Some(Duration::from_secs(10)))
            .tls_config(tls)
            .build();
        Web(config.into())
    }

    /// A GET request that names Paxon NT and its version, and nothing else.
    fn request(&self, url: &str) -> ureq::RequestBuilder<WithoutBody> {
        let agent = format!("Paxon-NT/{}", env!("CARGO_PKG_VERSION"));
        self.0.get(url).header("User-Agent", agent)
    }

    /// GitHub's answer about the latest release, from its API at `url`.
    pub fn latest(&self, url: &str) -> Result<String, String> {
        let request = self.request(url).header("Accept", "application/vnd.github+json");
        let mut response = request.call().map_err(|e| e.to_string())?;
        response.body_mut().read_to_string().map_err(|e| e.to_string())
    }

    /// The text at `url`.
    pub fn text(&self, url: &str) -> Result<String, String> {
        let mut response = self.request(url).call().map_err(|e| e.to_string())?;
        response.body_mut().read_to_string().map_err(|e| e.to_string())
    }

    /// The file at `url`, given to `take` piece by piece with its length, if the server tells.
    pub fn read(&self, url: &str, take: &mut Take) -> Result<(), String> {
        let mut response = self.request(url).call().map_err(|e| e.to_string())?;
        let total = response.body().content_length();
        let mut reader = response.body_mut().as_reader();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            match reader.read(&mut buffer).map_err(|e| e.to_string())? {
                0 => return Ok(()),
                n => take(&buffer[..n], total)?,
            }
        }
    }
}
