//! AES-CBC и деобфускация статического ключа MT5 Web Terminal.

use aes::{Aes128, Aes192, Aes256};
use cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use sha1::{Digest, Sha1};

use crate::constants::{CID_LEN, OBFUSCATED_STATIC_KEY};
use crate::error::{Error, Result};

/// Обратная обфускация строк бандла: символ −1, кроме 28→`&` и 23→`!`.
pub fn deobfuscate(s: &str) -> String {
    s.chars()
        .map(|r| match r as u32 {
            28 => '&',
            23 => '!',
            n => char::from_u32(n.wrapping_sub(1)).unwrap_or('\0'),
        })
        .collect()
}

fn validate_aes_key_len(n: usize) -> Result<()> {
    match n {
        16 | 24 | 32 => Ok(()),
        _ => Err(Error::crypto(format!("недопустимая длина AES-ключа {n}"))),
    }
}

/// Статический AES-ключ handshake (cmd 0).
pub fn static_key() -> Result<Vec<u8>> {
    let hex_key = deobfuscate(OBFUSCATED_STATIC_KEY);
    let key = hex_decode(&hex_key).map_err(|e| Error::crypto(format!("static key hex: {e}")))?;
    validate_aes_key_len(key.len())?;
    Ok(key)
}

fn pkcs7_pad(data: &[u8], block_size: usize) -> Vec<u8> {
    let pad_len = block_size - (data.len() % block_size);
    let mut out = Vec::with_capacity(data.len() + pad_len);
    out.extend_from_slice(data);
    out.extend(std::iter::repeat(pad_len as u8).take(pad_len));
    out
}

fn pkcs7_unpad(data: &[u8], block_size: usize) -> Result<Vec<u8>> {
    if data.is_empty() {
        return Err(Error::crypto("пустой блок для unpad"));
    }
    let pad_len = data[data.len() - 1] as usize;
    if pad_len == 0 || pad_len > block_size || pad_len > data.len() {
        return Err(Error::crypto("некорректный PKCS#7 padding"));
    }
    if data[data.len() - pad_len..]
        .iter()
        .any(|&b| b as usize != pad_len)
    {
        return Err(Error::crypto("повреждённый PKCS#7 padding"));
    }
    Ok(data[..data.len() - pad_len].to_vec())
}

fn encrypt_block(key: &[u8], block: &mut [u8; 16]) -> Result<()> {
    let mut ga = GenericArray::clone_from_slice(block);
    match key.len() {
        16 => {
            Aes128::new_from_slice(key)
                .map_err(|e| Error::crypto(format!("aes128: {e}")))?
                .encrypt_block(&mut ga);
        }
        24 => {
            Aes192::new_from_slice(key)
                .map_err(|e| Error::crypto(format!("aes192: {e}")))?
                .encrypt_block(&mut ga);
        }
        32 => {
            Aes256::new_from_slice(key)
                .map_err(|e| Error::crypto(format!("aes256: {e}")))?
                .encrypt_block(&mut ga);
        }
        _ => unreachable!(),
    }
    block.copy_from_slice(&ga);
    Ok(())
}

fn decrypt_block(key: &[u8], block: &mut [u8; 16]) -> Result<()> {
    let mut ga = GenericArray::clone_from_slice(block);
    match key.len() {
        16 => {
            Aes128::new_from_slice(key)
                .map_err(|e| Error::crypto(format!("aes128: {e}")))?
                .decrypt_block(&mut ga);
        }
        24 => {
            Aes192::new_from_slice(key)
                .map_err(|e| Error::crypto(format!("aes192: {e}")))?
                .decrypt_block(&mut ga);
        }
        32 => {
            Aes256::new_from_slice(key)
                .map_err(|e| Error::crypto(format!("aes256: {e}")))?
                .decrypt_block(&mut ga);
        }
        _ => unreachable!(),
    }
    block.copy_from_slice(&ga);
    Ok(())
}

fn aes_cbc_encrypt_blocks(key: &[u8], padded: &[u8]) -> Result<Vec<u8>> {
    let mut out = padded.to_vec();
    let mut prev = [0u8; 16];
    for chunk in out.chunks_mut(16) {
        let mut block = [0u8; 16];
        block.copy_from_slice(chunk);
        for i in 0..16 {
            block[i] ^= prev[i];
        }
        encrypt_block(key, &mut block)?;
        chunk.copy_from_slice(&block);
        prev = block;
    }
    Ok(out)
}

fn aes_cbc_decrypt_blocks(key: &[u8], enc: &[u8]) -> Result<Vec<u8>> {
    let mut out = enc.to_vec();
    let mut prev = [0u8; 16];
    for chunk in out.chunks_mut(16) {
        let mut block = [0u8; 16];
        block.copy_from_slice(chunk);
        let saved = block;
        decrypt_block(key, &mut block)?;
        for i in 0..16 {
            block[i] ^= prev[i];
        }
        chunk.copy_from_slice(&block);
        prev = saved;
    }
    Ok(out)
}

/// AES-CBC с нулевым IV и PKCS#7 (как Web Crypto).
pub fn encrypt_aes_cbc(plain: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    validate_aes_key_len(key.len())?;
    let padded = pkcs7_pad(plain, 16);
    aes_cbc_encrypt_blocks(key, &padded)
}

/// Расшифровка AES-CBC + PKCS#7.
pub fn decrypt_aes_cbc(enc: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    validate_aes_key_len(key.len())?;
    if enc.is_empty() || enc.len() % 16 != 0 {
        return Err(Error::crypto(format!(
            "длина шифртекста {} не кратна блоку",
            enc.len()
        )));
    }
    let plain = aes_cbc_decrypt_blocks(key, enc)?;
    pkcs7_unpad(&plain, 16)
}

/// 16-байтовый device fingerprint (SHA-1 seed, первые 16 байт).
pub fn device_cid(seed: &str) -> Vec<u8> {
    let seed = if seed.trim().is_empty() {
        "rust-metatrader-connector"
    } else {
        seed
    };
    let sum = Sha1::digest(seed.as_bytes());
    sum[..CID_LEN].to_vec()
}

mod hex {
    pub fn decode(s: &str) -> Result<Vec<u8>, String> {
        let s = s.trim();
        if s.len() % 2 != 0 {
            return Err("hex: нечётная длина".into());
        }
        let mut out = Vec::with_capacity(s.len() / 2);
        let bytes = s.as_bytes();
        for i in 0..out.capacity() {
            let hi = hex_val(bytes[2 * i])?;
            let lo = hex_val(bytes[2 * i + 1])?;
            out.push((hi << 4) | lo);
        }
        Ok(out)
    }

    fn hex_val(c: u8) -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => Err("hex: недопустимый символ".into()),
        }
    }

    pub fn encode(b: &[u8]) -> String {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(b.len() * 2);
        for v in b {
            out.push(DIGITS[(v >> 4) as usize] as char);
            out.push(DIGITS[(v & 0x0f) as usize] as char);
        }
        out
    }
}

pub(crate) use hex::{decode as hex_decode, encode as hex_encode};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn статический_ключ_деобфусцируется_в_aes256() {
        let key = static_key().unwrap();
        assert_eq!(key.len(), 32);
        assert_eq!(key[0], 0x02);
        assert_eq!(key[1], 0xde);
    }

    #[test]
    fn деобфускация_спецсимволов() {
        let input: String = [
            '2',
            char::from_u32(28).unwrap(),
            char::from_u32(23).unwrap(),
            ':',
            'g',
        ]
        .into_iter()
        .collect();
        assert_eq!(deobfuscate(&input), "1&!9f");
    }

    #[test]
    fn aes_cbc_roundtrip() {
        let key = static_key().unwrap();
        let plain = b"MT5 web terminal inner message";
        let enc = encrypt_aes_cbc(plain, &key).unwrap();
        assert_eq!(enc.len() % 16, 0);
        let dec = decrypt_aes_cbc(&enc, &key).unwrap();
        assert_eq!(dec, plain);
    }
}
