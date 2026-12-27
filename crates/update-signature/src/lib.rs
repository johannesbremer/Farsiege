//! Detached RFC 10073 signatures over the exact versioned SHA256SUMS bytes.
//! Use the raw RFC methods with empty context. Abri's default methods add a second prehash.
use abri_sig::{OperationalAlg, OperationalComposite};
use base64::prelude::*;

pub const SUITE: OperationalComposite = OperationalComposite::new(OperationalAlg::MlDsa87EcdsaP384Sha512);
pub const MAX_SIGNATURE_BYTES: u64 = SUITE.alg().max_signature_len() as u64;

pub fn encode_public_key(bytes: &[u8]) -> String {
    BASE64_STANDARD.encode(bytes)
}

pub fn verify(public_key: &str, message: &[u8], signature: &[u8]) -> Result<(), abri_sig::Error> {
    let key = BASE64_STANDARD.decode(public_key.trim()).map_err(|_| abri_sig::Error::InvalidPublicKey)?;
    SUITE.rfc10073_verify(&key, message, signature, b"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appendix_e_requires_both_components() {
        // RFC Editor, RFC 10073 Appendix E, id-MLDSA87-ECDSA-P384-SHA512, pk and s.
        let key = include_str!("../rfc10073.pk");
        let message = b"The quick brown fox jumps over the lazy dog.";
        let mut signature = BASE64_STANDARD.decode(include_str!("../rfc10073.s").trim()).unwrap();
        verify(key, message, &signature).unwrap();
        let (ml, ec) = SUITE.split_signature(&signature).unwrap();
        assert!(verify(key, message, ml).is_err());
        assert!(verify(key, message, ec).is_err());
        for index in [0, signature.len() - 1] {
            signature[index] ^= 1;
            assert!(verify(key, message, &signature).is_err());
            signature[index] ^= 1;
        }
        signature.push(0);
        assert!(verify(key, message, &signature).is_err());
    }
}
