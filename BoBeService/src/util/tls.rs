pub(crate) fn install_crypto_provider() {
    drop(rustls::crypto::aws_lc_rs::default_provider().install_default());
}
