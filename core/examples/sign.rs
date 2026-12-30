//! Signs a release: sign new <key> <public key>   or   sign <key> <file> <asset> <version>
//! The second writes <file>.minisig. Its signed comment names asset and version, so nobody can offer an old file as a new one.

use minisign::{KeyPair, PublicKey, SecretKeyBox};
use std::fs;
use std::path::Path;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["new", key, public] => {
            assert!(!Path::new(key).exists(), "There is a key already. Without it nobody could update.");
            let pair = KeyPair::generate_encrypted_keypair(Some(String::new())).unwrap();
            fs::create_dir_all(Path::new(key).parent().unwrap()).unwrap();
            fs::write(key, pair.sk.to_box(None).unwrap().to_string()).unwrap();
            fs::write(public, pair.pk.to_base64() + "\n").unwrap();
        }
        [key, file, asset, version] => {
            let secret = SecretKeyBox::from_string(&fs::read_to_string(key).expect("the key")).unwrap().into_secret_key(Some(String::new())).expect("a key without a password");
            let data = fs::read(file).expect("the file");
            let signature = minisign::sign(None, &secret, &data[..], Some(&format!("{asset} {version}")), None).unwrap().to_string();
            let public = PublicKey::from_secret_key(&secret).unwrap().to_base64();
            assert_eq!(public, include_str!("../release.pub").trim(), "This key does not belong to the app.");
            fs::write(format!("{file}.minisig"), signature).unwrap();
        }
        _ => panic!("sign new <key> <public key>   or   sign <key> <file> <asset> <version>"),
    }
}
