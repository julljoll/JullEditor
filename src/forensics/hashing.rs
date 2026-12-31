use md5::Md5;
use serde_json::{json, Value};
use sha2::{Digest, Sha256, Sha512};
use std::fs::File;
use std::io::Read;
use std::path::Path;

const CHUNK: usize = 1024 * 1024;

pub fn hash_file(path: &Path) -> std::io::Result<Value> {
    let mut file = File::open(path)?;
    let mut sha256 = Sha256::new();
    let mut sha512 = Sha512::new();
    let mut md5 = Md5::new();
    let mut buf = vec![0u8; CHUNK];

    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let slice = &buf[..n];
        sha256.update(slice);
        sha512.update(slice);
        md5.update(slice);
    }

    Ok(json!({
        "sha256": hex::encode(sha256.finalize()),
        "sha512": hex::encode(sha512.finalize()),
        "md5": hex::encode(md5.finalize()),
    }))
}
