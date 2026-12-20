use std::path::Path;
// Die geprüfte temporäre Datei liegt im selben Ordner. Auch ein konkurrierend
// entstandenes Ziel wird nie überschrieben. Unter Windows muss der Datenträger
// dafür keine Hardlinks unterstützen.
#[cfg(windows)]
pub(crate) fn install_new(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    fn wide(p: &Path) -> std::io::Result<Vec<u16>> {
        let parent = p
            .parent()
            .filter(|v| !v.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let name = p.file_name().ok_or(std::io::ErrorKind::InvalidInput)?;
        // canonicalize liefert unter Windows auch bei sehr langen Ordnernamen
        // einen absoluten, für Win32 geeigneten Pfad. Das Ziel existiert noch nicht.
        let absolute = std::fs::canonicalize(parent)?.join(name);
        let mut v: Vec<_> = absolute.as_os_str().encode_wide().collect();
        if v.contains(&0) {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        v.push(0);
        Ok(v)
    }
    let (a, b) = (wide(from)?, wide(to)?);
    // Beide nullterminierten Pfade bleiben bis nach dem synchronen Aufruf gültig.
    // MoveFileW schlägt fehl, falls das Ziel schon existiert.
    if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(a.as_ptr(), b.as_ptr()) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
pub(crate) fn install_new(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::hard_link(from, to)
}
