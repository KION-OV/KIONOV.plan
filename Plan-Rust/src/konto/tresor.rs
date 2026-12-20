//! Windows DPAPI (Benutzer), Linux Secret Service. Keine Klartext-Alternative.
//! Die Sperre gilt über Prozesse hinweg und wird vor dem Browseraufruf freigegeben.
use super::{oauth, Resultat};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;
const LOCKED: &str = "Kontospeicher belegt. Bitte kurz warten und erneut versuchen.";
const LOCK_ERR: &str =
    "Geschützter Kontospeicher nicht verfügbar. Lokales Zeichnen ist weiter möglich.";
const BAD: &str = "Der geschützte Kontospeicher ist nicht lesbar. Keine Änderung vorgenommen.";
const LIMIT: usize = 2 * 1024 * 1024;
pub(super) struct Vault {
    root: PathBuf,
    _lock: File,
}
impl Vault {
    pub fn open() -> Resultat<Self> {
        #[cfg(windows)]
        let home = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".config")));
        let home = home.filter(|p| p.is_absolute()).ok_or(LOCK_ERR)?;
        Self::at(home.join("KIONOV/Plan/ChatGPT"))
    }
    fn at(root: PathBuf) -> Resultat<Self> {
        fs::create_dir_all(&root).map_err(|_| LOCK_ERR)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).map_err(|_| LOCK_ERR)?;
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("konto.lock"))
            .map_err(|_| LOCK_ERR)?;
        lock.try_lock().map_err(|_| LOCKED)?;
        Ok(Self { root, _lock: lock })
    }
    pub fn host(&self) -> Resultat<String> {
        let path = self.root.join("installation");
        if !path.try_exists().map_err(|_| LOCK_ERR)? {
            let s = oauth::host_id()?;
            crate::dateien::publish(&path, s.as_bytes(), |_| Ok(()))?;
            return Ok(s);
        }
        let id = fs::read_to_string(path).map_err(|_| BAD)?;
        if id.len() != 45
            || !id.starts_with("urn:uuid:")
            || !id[9..].bytes().all(|v| v == b'-' || v.is_ascii_hexdigit())
        {
            return Err(BAD.into());
        }
        Ok(id)
    }
    pub fn read(&self) -> Resultat<Option<Zeroizing<Vec<u8>>>> {
        let path = self.root.join("profile.bin");
        if !path.try_exists().map_err(|_| LOCK_ERR)? {
            return Ok(None);
        }
        let info = path.symlink_metadata().map_err(|_| BAD)?;
        if !info.is_file() || info.len() > LIMIT as u64 {
            return Err(BAD.into());
        }
        let bytes = fs::read(&path).map_err(|_| BAD)?;
        secure::read(&path, &bytes).map(Some)
    }
    pub fn save(&self, buf: &[u8]) -> Resultat<()> {
        if buf.is_empty() || buf.len() >= LIMIT - 8192 {
            return Err(BAD.into());
        }
        secure::write(&self.root.join("profile.bin"), buf)
    }
}
#[cfg(windows)]
mod secure {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    use zeroize::Zeroize;
    fn transform(source: &[u8], protect: bool) -> Resultat<Zeroizing<Vec<u8>>> {
        if source.is_empty() || source.len() > LIMIT {
            return Err(BAD.into());
        }
        let src = CRYPT_INTEGER_BLOB {
            cbData: source.len() as u32,
            pbData: source.as_ptr().cast_mut(),
        };
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };
        // DPAPI liest src synchron und liefert einen mit LocalAlloc angelegten
        // Puffer. Er wird sofort kopiert, überschrieben und wieder freigegeben.
        unsafe {
            let success = if protect {
                CryptProtectData(
                    &src,
                    null(),
                    null(),
                    null_mut(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            } else {
                CryptUnprotectData(
                    &src,
                    null_mut(),
                    null(),
                    null_mut(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            };
            if success == 0 || out.pbData.is_null() {
                return Err(if protect { LOCK_ERR } else { BAD }.into());
            }
            let mem = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
            let result = Zeroizing::new(mem.to_vec());
            mem.zeroize();
            LocalFree(out.pbData.cast());
            Ok(result)
        }
    }
    pub(super) fn write(path: &Path, bytes: &[u8]) -> Resultat<()> {
        let sealed = transform(bytes, true)?;
        crate::dateien::publish(path, &sealed, |b| {
            if transform(b, false)?.as_slice() != bytes {
                return Err(BAD.into());
            }
            Ok(())
        })
    }
    pub(super) fn read(_: &Path, bytes: &[u8]) -> Resultat<Zeroizing<Vec<u8>>> {
        transform(bytes, false)
    }
}
#[cfg(target_os = "linux")]
mod secure {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::io::Write;
    use std::process::{Command, Stdio};
    fn id(bytes: &[u8]) -> Resultat<&str> {
        let s = std::str::from_utf8(bytes).map_err(|_| BAD)?;
        if !s.starts_with("urn:uuid:")
            || s.len() != 45
            || !s[9..].bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())
        {
            return Err(BAD.into());
        }
        Ok(s)
    }
    fn cmd(op: &str, key: &str) -> Command {
        let mut c = Command::new("/usr/bin/secret-tool");
        c.arg(op);
        if op == "store" {
            c.arg("--label=KIONOV.plan – ChatGPT");
        }
        c.args(["application", "KIONOV.plan", "registration", key])
            .stderr(Stdio::null());
        c
    }
    pub(super) fn read(_: &Path, bytes: &[u8]) -> Resultat<Zeroizing<Vec<u8>>> {
        let out = cmd("lookup", id(bytes)?).output().map_err(|_| LOCK_ERR)?;
        let raw = Zeroizing::new(out.stdout);
        if !out.status.success() || raw.is_empty() || raw.len() > 2 * LIMIT {
            return Err(BAD.into());
        }
        let encoded = std::str::from_utf8(&raw).map_err(|_| BAD)?;
        Ok(Zeroizing::new(
            STANDARD.decode(encoded.trim()).map_err(|_| BAD)?,
        ))
    }
    pub(super) fn write(path: &Path, bytes: &[u8]) -> Resultat<()> {
        let key = if path.exists() {
            id(&fs::read(path).map_err(|_| BAD)?)?.to_owned()
        } else {
            oauth::host_id()?
        };
        let mut child = cmd("store", &key)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|_| LOCK_ERR)?;
        let secret = Zeroizing::new(STANDARD.encode(bytes));
        let sent = child
            .stdin
            .take()
            .ok_or(LOCK_ERR)?
            .write_all(secret.as_bytes());
        if !child.wait().map_err(|_| LOCK_ERR)?.success() || sent.is_err() {
            return Err(LOCK_ERR.into());
        }
        if read(path, key.as_bytes())?.as_slice() != bytes {
            return Err(BAD.into());
        }
        if !path.exists() {
            crate::dateien::publish(path, key.as_bytes(), |_| Ok(()))?;
        }
        Ok(())
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
mod secure {
    use super::*;
    pub(super) fn read(_: &Path, _: &[u8]) -> Resultat<Zeroizing<Vec<u8>>> {
        Err(LOCK_ERR.into())
    }
    pub(super) fn write(_: &Path, _: &[u8]) -> Resultat<()> {
        Err(LOCK_ERR.into())
    }
}
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn local_user_encryption_rotation_and_tamper() {
        let dir = std::env::temp_dir().join(format!(
            "kplan-test-{}",
            oauth::host_id().unwrap().replace(':', "_")
        ));
        let v = Vault::at(dir.clone()).unwrap();
        assert_eq!(v.host().unwrap(), v.host().unwrap());
        assert!(Vault::at(dir.clone()).is_err());
        assert!(v.read().unwrap().is_none());
        for clear in [b"synthetic A", b"synthetic B"] {
            v.save(clear).unwrap();
            let cipher = fs::read(dir.join("profile.bin")).unwrap();
            assert!(!cipher.windows(clear.len()).any(|x| x == clear));
            assert_eq!(v.read().unwrap().unwrap().as_slice(), clear);
        }
        let mut bytes = fs::read(dir.join("profile.bin")).unwrap();
        let i = bytes.len() / 2;
        bytes[i] ^= 1;
        fs::write(dir.join("profile.bin"), bytes).unwrap();
        assert!(v.read().is_err());
        drop(v);
        for f in ["profile.bin", "installation", "konto.lock"] {
            let _ = fs::remove_file(dir.join(f));
        }
        let _ = fs::remove_dir(dir);
    }
}
