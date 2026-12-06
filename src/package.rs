use anyhow::{Result, bail};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub struct App {
    pub file_name: String,
    pub sha256: String,
    pub root: PathBuf,
    pub binary: PathBuf,
    pub appimage: bool,
}

// the squashfs part follows the end of the ELF
fn squashfs_offset(elf: &[u8]) -> Result<u64> {
    if elf.len() < 64 || &elf[..4] != b"\x7fELF" || elf[4] != 2 {
        bail!("not a 64-bit ELF AppImage");
    }
    let section_headers = u64::from_le_bytes(elf[0x28..0x30].try_into()?);
    let entry_size = u16::from_le_bytes(elf[0x3a..0x3c].try_into()?) as u64;
    let entries = u16::from_le_bytes(elf[0x3c..0x3e].try_into()?) as u64;
    let offset = section_headers + entry_size * entries;
    let magic = usize::try_from(offset)?;
    if elf.get(magic..magic + 4) != Some(b"hsqs") {
        bail!("no squashfs found after the ELF header");
    }
    Ok(offset)
}

fn unpack_appimage(package: &Path, data: &[u8], root: &Path) -> Result<()> {
    let offset = squashfs_offset(data)?;
    let status = Command::new("unsquashfs")
        .args(["-q", "-n", "-no-xattrs", "-o", &offset.to_string(), "-d"])
        .arg(root)
        .arg(package)
        .status()?;
    if !status.success() {
        bail!("unsquashfs failed");
    }
    Ok(())
}

// full.distro from discord's cdn: brotli tar, files/ holds what the AppImage has in usr/
fn unpack_distro(package: &Path, root: &Path) -> Result<()> {
    let usr = root.join("usr");
    fs::create_dir_all(&usr)?;
    let mut brotli = Command::new("brotli")
        .arg("-dc")
        .arg(package)
        .stdout(Stdio::piped())
        .spawn()?;
    let status = Command::new("tar")
        .args(["-x", "--strip-components=1", "-C"])
        .arg(&usr)
        .arg("files")
        .stdin(brotli.stdout.take().unwrap())
        .status()?;
    if !brotli.wait()?.success() || !status.success() {
        bail!("unpacking the distro package failed");
    }
    Ok(())
}

pub fn unpack(package: &Path, scratch: &Path) -> Result<App> {
    let data = fs::read(package)?;
    let root = scratch.join("app");
    let appimage = data.starts_with(b"\x7fELF");
    if appimage {
        unpack_appimage(package, &data, &root)?;
    } else {
        unpack_distro(package, &root)?;
    }
    // package 2.0.2 renamed the executable
    let Some(binary) = ["usr/bin/discord-phoenix", "usr/bin/DiscordDevelopment"]
        .iter()
        .map(|p| root.join(p))
        .find(|p| p.exists())
    else {
        bail!("usr/bin/discord-phoenix not found: is it really Phoenix?");
    };
    Ok(App {
        file_name: env_name(package),
        sha256: Sha256::digest(&data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        root,
        binary,
        appimage,
    })
}

// the container mounts the file under a fixed name
fn env_name(path: &Path) -> String {
    std::env::var("PACKAGE_NAME").unwrap_or_else(|_| {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    })
}
