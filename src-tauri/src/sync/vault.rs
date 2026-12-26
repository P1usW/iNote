//! The only plaintext in the index is the format and the two wrapped copies
//! of the repository key. File names, profile identities and hashes stay inside.
use super::*;
use base64::{prelude::BASE64_URL_SAFE_NO_PAD as B64, Engine};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use ring::{
    aead, digest, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use std::{
    io::{Read, Write},
    num::NonZeroU32,
};
use zeroize::Zeroizing;

const PART: usize = 4 * 1024 * 1024;
const MAX_SIZE: usize = 512 * 1024 * 1024;
pub type Key = Zeroizing<[u8; 32]>;

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| anyhow!("crypto"))?;
    Ok(bytes)
}

pub fn recovery_code() -> Result<String> {
    Ok(B64.encode(random::<32>()?))
}

pub fn decode_key(value: &str) -> Result<Key> {
    let bytes = Zeroizing::new(B64.decode(value.trim()).map_err(|_| anyhow!("unlock"))?);
    Ok(Zeroizing::new(
        bytes.as_slice().try_into().map_err(|_| anyhow!("unlock"))?,
    ))
}

fn password_key(password: &str, salt: &str) -> Key {
    let mut key = Key::default();
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(600_000).unwrap(),
        salt.as_bytes(),
        password.as_bytes(),
        key.as_mut(),
    );
    key
}

fn cipher(key: &Key) -> Result<aead::LessSafeKey> {
    let raw =
        aead::UnboundKey::new(&aead::AES_256_GCM, key.as_ref()).map_err(|_| anyhow!("crypto"))?;
    Ok(aead::LessSafeKey::new(raw))
}

fn seal(key: &Key, label: &str, mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    let nonce = random::<12>()?;
    cipher(key)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(label.as_bytes()),
            &mut bytes,
        )
        .map_err(|_| anyhow!("crypto"))?;
    bytes.extend_from_slice(&nonce);
    Ok(bytes)
}

fn open(key: &Key, label: &str, mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    ensure!(bytes.len() >= 28, "invalidSnapshot");
    let offset = bytes.len() - 12;
    let nonce =
        aead::Nonce::try_assume_unique_for_key(&bytes[offset..]).map_err(|_| anyhow!("crypto"))?;
    bytes.truncate(offset);
    let len = cipher(key)?
        .open_in_place(nonce, aead::Aad::from(label.as_bytes()), &mut bytes)
        .map_err(|_| anyhow!("unlock"))?
        .len();
    bytes.truncate(len);
    Ok(bytes)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Vault {
    format: u32,
    salt: String,
    password: String,
    recovery: String,
    index: String,
}

impl Vault {
    pub fn create(repo: u64, password: &str, recovery: &str) -> Result<(Self, Key)> {
        ensure!(
            password.chars().count() >= 10 && !password.trim().is_empty(),
            "password"
        );
        let key = Zeroizing::new(random::<32>()?);
        let salt = B64.encode(random::<16>()?);
        let wrap = |k: &Key, kind: &str| -> Result<String> {
            Ok(B64.encode(seal(k, &format!("inote:1:{repo}:{kind}"), key.to_vec())?))
        };
        let mut vault = Self {
            format: 1,
            password: wrap(&password_key(password, &salt), "password")?,
            recovery: wrap(&decode_key(recovery)?, "recovery")?,
            salt,
            index: String::new(),
        };
        vault.update(repo, &key, &Index::new())?;
        Ok((vault, key))
    }

    pub fn parse(raw: &[u8]) -> Result<Self> {
        let vault: Self = serde_json::from_slice(raw).map_err(|_| anyhow!("unsupportedFormat"))?;
        ensure!(
            vault.format == 1 && vault.salt.len() == 22,
            "unsupportedFormat"
        );
        Ok(vault)
    }

    pub fn unlock(&self, repo: u64, secret: &str, recovery: bool) -> Result<Key> {
        let (key, kind, wrapped) = if recovery {
            (decode_key(secret)?, "recovery", &self.recovery)
        } else {
            (password_key(secret, &self.salt), "password", &self.password)
        };
        let raw = Zeroizing::new(open(
            &key,
            &format!("inote:1:{repo}:{kind}"),
            B64.decode(wrapped)?,
        )?);
        Ok(Zeroizing::new(
            raw.as_slice().try_into().map_err(|_| anyhow!("unlock"))?,
        ))
    }

    pub fn read(&self, repo: u64, key: &Key) -> Result<Index> {
        let bytes = open(
            key,
            &format!("inote:1:{repo}:index"),
            B64.decode(&self.index)?,
        )?;
        let index: Index = serde_json::from_slice(&bytes)?;
        for entry in index.values() {
            ensure!(
                !entry.history.is_empty()
                    && entry.parts.len() <= MAX_SIZE / PART
                    && !entry.parts.is_empty(),
                "invalidSnapshot"
            );
        }
        Ok(index)
    }

    pub fn update(&mut self, repo: u64, key: &Key, index: &Index) -> Result<()> {
        self.index = B64.encode(seal(
            key,
            &format!("inote:1:{repo}:index"),
            serde_json::to_vec(index)?,
        )?);
        Ok(())
    }
}

pub type Index = std::collections::BTreeMap<String, Entry>;

#[derive(Serialize, Deserialize)]
pub struct Entry {
    pub login: String,
    pub at: u64,
    pub history: Vec<String>,
    pub parts: Vec<Part>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Part {
    pub sha: String,
    hash: String,
}

impl Entry {
    pub fn latest(&self) -> &str {
        self.history.last().expect("validated snapshot history")
    }

    pub fn behind(&self, base: Option<&str>) -> Option<usize> {
        let base = base?;
        self.history.iter().rev().position(|v| v == base)
    }

    // Digests are inside the encrypted index. Unchanged parts reuse the actual
    // ciphertext; every new encryption has an independent random nonce.
    pub fn build(
        data: &ProfileData,
        key: &Key,
        prior: Option<&Self>,
        mut upload: impl FnMut(Vec<u8>) -> Result<String>,
    ) -> Result<Option<Self>> {
        let raw = serde_json::to_vec(data)?;
        ensure!(raw.len() <= MAX_SIZE, "size");
        let mut parts = Vec::new();
        let mut changed = false;
        for (i, slice) in raw.chunks(PART).enumerate() {
            let hash = B64.encode(digest::digest(&digest::SHA256, slice));
            if let Some(old) = prior
                .and_then(|p| p.parts.get(i))
                .filter(|part| part.hash == hash)
            {
                parts.push(old.clone());
                continue;
            }
            changed = true;
            let mut writer = ZlibEncoder::new(Vec::new(), Compression::fast());
            writer.write_all(slice)?;
            let sealed = seal(key, &format!("part:1:{}:{i}", data.id), writer.finish()?)?;
            let sha = upload(sealed)?;
            parts.push(Part { sha, hash });
        }
        if !changed && prior.is_some_and(|p| p.parts.len() == parts.len()) {
            return Ok(None);
        }
        let mut history = prior.map(|p| p.history.clone()).unwrap_or_default();
        history.push(B64.encode(random::<16>()?));
        Ok(Some(Self {
            login: data.login.clone(),
            at: now(),
            history,
            parts,
        }))
    }

    pub fn download(
        &self,
        id: &str,
        key: &Key,
        mut fetch: impl FnMut(&str) -> Result<Vec<u8>>,
    ) -> Result<ProfileData> {
        let mut raw = Vec::new();
        for (i, part) in self.parts.iter().enumerate() {
            let compressed = open(key, &format!("part:1:{id}:{i}"), fetch(&part.sha)?)?;
            let start = raw.len();
            let count = ZlibDecoder::new(compressed.as_slice())
                .take((PART + 1) as u64)
                .read_to_end(&mut raw)?;
            ensure!(
                count <= PART
                    && B64.encode(digest::digest(&digest::SHA256, &raw[start..])) == part.hash,
                "invalidSnapshot"
            );
        }
        let data: ProfileData = serde_json::from_slice(&raw)?;
        ensure!(data.id == id && data.login == self.login, "invalidSnapshot");
        Ok(data)
    }
}
