use crate::{SCRATCH, certificates::BUNDLE, package::App};
use anyhow::Result;
use std::{
    fs::{self, File},
    os::unix::{fs::chown, process::CommandExt},
    path::Path,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::Duration,
};

const USER: u32 = 1000;
const DISPLAY: &str = ":9";

// kills the whole process group
pub struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        unsafe { libc::kill(-(self.0.id() as i32), libc::SIGKILL) };
        let _ = self.0.wait();
    }
}

pub fn start_screen() -> Result<Running> {
    let child = Command::new("Xvfb")
        .args([DISPLAY, "-screen", "0", "1280x800x24", "-nolisten", "tcp"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    sleep(Duration::from_secs(1));
    Ok(Running(child))
}

pub fn log_path(name: &str) -> String {
    format!("{SCRATCH}/{name}.log")
}

pub fn launch(app: &App, name: &str) -> Result<Running> {
    let home = format!("{SCRATCH}/home-{name}");
    let runtime = format!("{home}/runtime");
    fs::create_dir_all(&runtime)?;
    for dir in [&home, &runtime] {
        chown(dir, Some(USER), Some(USER))?;
    }
    fs::set_permissions(
        &runtime,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )?;
    let log = File::create(log_path(name))?;
    let script = "printf '\\n' | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1; \
        openbox >/dev/null 2>&1 & exec \"$PHOENIX\"";
    let mut command = Command::new("dbus-run-session");
    command
        .args(["--", "sh", "-c", script])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &home)
        .env("USER", "app")
        .env("LANG", "en_US.UTF-8")
        .env("DISPLAY", DISPLAY)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("XDG_SESSION_TYPE", "x11")
        .env("SSL_CERT_FILE", BUNDLE)
        .env("PHOENIX", &app.binary)
        .current_dir(&home)
        .uid(USER)
        .gid(USER)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0);
    if app.appimage {
        // like the AppImage launcher does
        command
            .env("APPIMAGE", format!("/opt/{}", app.file_name))
            .env("APPDIR", &app.root);
    }
    Ok(Running(command.spawn()?))
}

pub fn screenshot(path: &Path) {
    let _ = Command::new("import")
        .args(["-display", DISPLAY, "-window", "root"])
        .arg(path)
        .status();
}
