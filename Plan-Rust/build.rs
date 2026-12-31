//! Native Windows icon and version metadata, also for offline GNU builds.
//! Keep the title, file properties and exported program version tied to Cargo.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=assets/KIONOV.plan.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let (machine, relocation): (u16, u16) =
        match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "x86_64" => (0x8664, 3),
            "x86" => (0x014c, 7),
            "aarch64" => (0xaa64, 2),
            "arm" => (0x01c4, 2),
            _ => {
                println!("cargo:warning=No Windows resource format for this target");
                return;
            }
        };
    let ico = fs::read("assets/KIONOV.plan.ico").expect("PLAN icon");
    let (data, addresses) = resources(&ico, &version_info());
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("plan-windows.obj");
    fs::write(&path, coff(machine, relocation, &data, &addresses)).unwrap();
    println!("cargo:rustc-link-arg-bin=kionov-plan={}", path.display());
}

fn utf16(value: &str) -> Vec<u8> {
    value
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn align(b: &mut Vec<u8>) {
    b.resize(b.len().next_multiple_of(4), 0);
}

// A VS_VERSIONINFO block stores string lengths in UTF-16 code units and
// binary lengths in bytes. Padding before the next sibling is not counted.
fn block(key: &str, text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let len = if text { value.len() / 2 } else { value.len() };
    let mut b = vec![0, 0];
    b.extend(u16::try_from(len).unwrap().to_le_bytes());
    b.extend(u16::from(text).to_le_bytes());
    b.extend(utf16(key));
    align(&mut b);
    b.extend(value);
    for child in children {
        align(&mut b);
        b.extend(child);
    }
    let size = u16::try_from(b.len()).unwrap();
    b[..2].copy_from_slice(&size.to_le_bytes());
    b
}

fn version_info() -> Vec<u8> {
    let component = |name| u32::from(env::var(name).unwrap().parse::<u16>().unwrap());
    let ms = component("CARGO_PKG_VERSION_MAJOR") << 16 | component("CARGO_PKG_VERSION_MINOR");
    let ls = component("CARGO_PKG_VERSION_PATCH") << 16;
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let fixed: Vec<u8> = [
        0xfeef04bd, 0x10000, ms, ls, ms, ls, 0x3f, 0, 0x40004, 1, 0, 0, 0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let strings = [
        ("CompanyName", "KIONOV"),
        ("FileDescription", "KIONOV.plan"),
        ("FileVersion", version.as_str()),
        ("InternalName", "kionov-plan"),
        ("OriginalFilename", "kionov-plan.exe"),
        ("ProductName", "KIONOV.plan"),
        ("ProductVersion", version.as_str()),
    ]
    .map(|(key, value)| block(key, true, &utf16(value), &[]));
    let table = block("040904B0", true, &[], &strings);
    let lang = block("Translation", false, &[0x09, 0x04, 0xb0, 0x04], &[]);
    block(
        "VS_VERSION_INFO",
        false,
        &fixed,
        &[
            block("StringFileInfo", true, &[], &[table]),
            block("VarFileInfo", true, &[], &[lang]),
        ],
    )
}

fn set(b: &mut [u8], pos: usize, v: usize) {
    b[pos..pos + 4].copy_from_slice(&u32::try_from(v).unwrap().to_le_bytes());
}

// PE resource tree with numeric identifiers and language-neutral leaves.
fn directory(b: &mut Vec<u8>, count: usize) -> usize {
    let start = b.len();
    b.resize(start + 16 + count * 8, 0);
    b[start + 14..start + 16].copy_from_slice(&u16::try_from(count).unwrap().to_le_bytes());
    start + 16
}
fn directory_entry(b: &mut Vec<u8>, pos: usize, id: usize, count: usize) -> usize {
    set(b, pos, id);
    let offset = b.len();
    set(b, pos + 4, offset | 0x80000000);
    directory(b, count)
}
fn resources(ico: &[u8], version: &[u8]) -> (Vec<u8>, Vec<usize>) {
    assert!(ico.starts_with(&[0, 0, 1, 0]));
    let count = u16::from_le_bytes(ico[4..6].try_into().unwrap()) as usize;
    assert!((1..=64).contains(&count));
    let mut group = ico[..6].to_vec();
    let mut images = Vec::new();
    for (i, entry) in ico[6..6 + count * 16].chunks_exact(16).enumerate() {
        let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let pos = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        assert!(pos >= 6 + count * 16 && size > 0);
        images.push(&ico[pos..pos + size]);
        group.extend(&entry[..12]);
        group.extend(((i + 1) as u16).to_le_bytes());
    }
    let mut b = Vec::new();
    let root = directory(&mut b, 3);
    let mut leaves = Vec::new();
    for (i, (kind, items)) in [
        (3, images.as_slice()),
        (14, &[group.as_slice()][..]),
        (16, &[version][..]),
    ]
    .into_iter()
    .enumerate()
    {
        let names = directory_entry(&mut b, root + i * 8, kind, items.len());
        for (j, &item) in items.iter().enumerate() {
            let lang = directory_entry(&mut b, names + j * 8, j + 1, 1);
            leaves.push((lang + 4, item));
        }
    }
    let mut addresses = Vec::new();
    let base = b.len();
    b.resize(base + 16 * leaves.len(), 0);
    for (i, (leaf, bytes)) in leaves.into_iter().enumerate() {
        let desc = base + i * 16;
        set(&mut b, leaf, desc);
        let start = b.len();
        set(&mut b, desc, start);
        set(&mut b, desc + 4, bytes.len());
        addresses.push(desc);
        b.extend(bytes);
        align(&mut b);
    }
    (b, addresses)
}

// A single .rsrc section. Each payload address needs an image-relative relocation.
fn coff(machine: u16, relocation: u16, data: &[u8], addresses: &[usize]) -> Vec<u8> {
    let mut obj = vec![0; 60];
    let rel = 60 + data.len();
    obj[..2].copy_from_slice(&machine.to_le_bytes());
    obj[2] = 1;
    set(&mut obj, 8, rel + 10 * addresses.len());
    set(&mut obj, 12, 1);
    obj[20..25].copy_from_slice(b".rsrc");
    set(&mut obj, 36, data.len());
    set(&mut obj, 40, 60);
    set(&mut obj, 44, rel);
    obj[52..54].copy_from_slice(&u16::try_from(addresses.len()).unwrap().to_le_bytes());
    set(&mut obj, 56, 0x40300040);
    obj.extend(data);
    for &offset in addresses {
        obj.extend((offset as u32).to_le_bytes());
        obj.extend(0u32.to_le_bytes());
        obj.extend(relocation.to_le_bytes());
    }
    obj.extend(b".rsrc\0\0\0");
    obj.extend([0, 0, 0, 0, 1, 0, 0, 0, 3, 0]);
    obj.extend(4u32.to_le_bytes());
    obj
}
