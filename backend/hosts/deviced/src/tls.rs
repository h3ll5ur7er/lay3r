//! Identities and certificate pinning for the app ⇄ node link (ADR-011, STRIDE H-08).
//!
//! There is no CA. Each side has a self-signed certificate; after pairing, each side pins the
//! other's certificate fingerprint (SHA-256 of the DER). Signatures inside the TLS handshake are
//! still verified with the provider's algorithms, so a peer must hold the pinned key.

use std::path::Path;
use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{
    CryptoProvider, WebPkiSupportedAlgorithms, verify_tls12_signature, verify_tls13_signature,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, Error, SignatureScheme};
use sha2::{Digest, Sha256};

/// A self-signed identity (certificate + private key).
#[derive(Debug)]
pub struct Identity {
    pub cert: CertificateDer<'static>,
    pub key: PrivatePkcs8KeyDer<'static>,
}

impl Clone for Identity {
    fn clone(&self) -> Self {
        Self {
            cert: self.cert.clone(),
            key: self.key.clone_key(),
        }
    }
}

impl Identity {
    /// Generate a new identity (`name` ends up in the certificate's subject).
    pub fn generate(name: &str) -> Result<Self, rcgen::Error> {
        let ck = rcgen::generate_simple_self_signed(vec![name.to_string()])?;
        Ok(Self {
            cert: ck.cert.der().clone(),
            key: PrivatePkcs8KeyDer::from(ck.signing_key.serialize_der()),
        })
    }

    /// Load from `dir`, or generate and store it there on first start.
    pub fn load_or_create(dir: &Path, name: &str) -> std::io::Result<Self> {
        let (cp, kp) = (dir.join("identity.crt.der"), dir.join("identity.key.der"));
        if let (Ok(cert), Ok(key)) = (std::fs::read(&cp), std::fs::read(&kp)) {
            return Ok(Self {
                cert: CertificateDer::from(cert),
                key: PrivatePkcs8KeyDer::from(key),
            });
        }
        std::fs::create_dir_all(dir)?;
        let id = Self::generate(name).map_err(std::io::Error::other)?;
        std::fs::write(&cp, id.cert.as_ref())?;
        std::fs::write(&kp, id.key.secret_pkcs8_der())?;
        restrict(&kp)?;
        Ok(id)
    }

    #[must_use]
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.cert)
    }
}

#[cfg(unix)]
fn restrict(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict(_: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Hex SHA-256 of a certificate.
#[must_use]
pub fn fingerprint(cert: &CertificateDer<'_>) -> String {
    lay3r_node::node::hex(&Sha256::digest(cert.as_ref()))
}

#[must_use]
pub fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn algorithms(p: &CryptoProvider) -> WebPkiSupportedAlgorithms {
    p.signature_verification_algorithms
}

/// Node side: every client must present a certificate (and prove its key); whether that
/// certificate is *paired* is decided after the handshake, because unpaired clients may pair.
#[derive(Debug)]
struct RequireClientCert(Arc<CryptoProvider>);

impl ClientCertVerifier for RequireClientCert {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    fn verify_client_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &algorithms(&self.0))
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &algorithms(&self.0))
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// App side: the node's certificate must match the pinned fingerprint. `None` only while
/// pairing, where the PAKE confirmation binds the fingerprint instead.
#[derive(Debug)]
struct PinnedServer {
    pin: Option<String>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinnedServer {
    fn verify_server_cert(
        &self,
        cert: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        match &self.pin {
            Some(pin) if *pin != fingerprint(cert) => Err(Error::General(
                "node certificate does not match the pinned fingerprint".into(),
            )),
            _ => Ok(ServerCertVerified::assertion()),
        }
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &algorithms(&self.provider))
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &algorithms(&self.provider))
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

pub fn server_config(id: &Identity) -> Result<Arc<rustls::ServerConfig>, Error> {
    let p = provider();
    let cfg = rustls::ServerConfig::builder_with_provider(p.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(Arc::new(RequireClientCert(p)))
        .with_single_cert(
            vec![id.cert.clone()],
            PrivateKeyDer::Pkcs8(id.key.clone_key()),
        )?;
    Ok(Arc::new(cfg))
}

pub fn client_config(
    id: &Identity,
    node_pin: Option<String>,
) -> Result<Arc<rustls::ClientConfig>, Error> {
    let p = provider();
    let cfg = rustls::ClientConfig::builder_with_provider(p.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedServer {
            pin: node_pin,
            provider: p,
        }))
        .with_client_auth_cert(
            vec![id.cert.clone()],
            PrivateKeyDer::Pkcs8(id.key.clone_key()),
        )?;
    Ok(Arc::new(cfg))
}

/// Client config for talking to a *printer* (Bambu MQTT/FTPS): TLS 1.2 or 1.3, no client
/// certificate, the printer's self-signed leaf accepted on first use and pinned afterwards.
pub fn device_client_config(pin: Option<String>) -> Result<Arc<rustls::ClientConfig>, Error> {
    let p = provider();
    let cfg = rustls::ClientConfig::builder_with_provider(p.clone())
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedServer { pin, provider: p }))
        .with_no_client_auth();
    Ok(Arc::new(cfg))
}
