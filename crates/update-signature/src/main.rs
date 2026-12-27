//! Build this tool before exposing the CI signing secret to the signing step.
use base64::prelude::*;
use rift_update_signature::{SUITE, verify};
use std::{
    env, fs,
    io::{self, IsTerminal, Write},
};
use zeroize::Zeroizing;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, public] if cmd == "keygen" => {
            if io::stdout().is_terminal() {
                return Err("Pipe the private key directly to a secret store".into());
            }
            let (pk, sk) = SUITE.keygen()?;
            let public_key = rift_update_signature::encode_public_key(&pk);
            let proof = SUITE.rfc10073_sign(&sk, b"key check", b"")?;
            verify(&public_key, b"key check", &proof)?;
            writeln!(fs::File::create_new(public)?, "{public_key}")?;
            let encoded = Zeroizing::new(BASE64_STANDARD.encode(&*sk));
            io::stdout().write_all(encoded.as_bytes())?;
        }
        [cmd, public, manifest, signature] if cmd == "sign" || cmd == "verify" => {
            let key = fs::read_to_string(public)?;
            let sums = fs::read(manifest)?;
            if cmd == "sign" {
                let encoded = Zeroizing::new(env::var("RIFTWARD_RFC10073_SIGNING_KEY")?);
                let secret = Zeroizing::new(BASE64_STANDARD.decode(encoded.trim())?);
                let sig = SUITE.rfc10073_sign(&secret, &sums, b"")?;
                verify(&key, &sums, &sig)?;
                fs::write(signature, sig)?;
            } else {
                verify(&key, &sums, &fs::read(signature)?)?;
            }
        }
        _ => {
            return Err(
                "Usage: rift-update-signature keygen PUBLIC | sign|verify PUBLIC MANIFEST SIGNATURE".into()
            );
        }
    }
    Ok(())
}
