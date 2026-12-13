use super::*;
use std::os::windows::process::CommandExt;
use std::process::Command;
fn link() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap())
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup\SoundSpace Phoenix check.lnk")
}
pub fn enabled() -> bool {
    link().exists()
}
pub fn phoenix() -> Option<PathBuf> {
    for base in [
        PathBuf::from(env::var_os("LOCALAPPDATA")?),
        PathBuf::from(env::var_os("ProgramData")?).join(env::var_os("USERNAME")?),
    ] {
        let dir = base.join("Discord");
        if !fs::read_to_string(dir.join("launcher_settings.toml"))
            .unwrap_or_default()
            .lines()
            .any(|l| l.split_whitespace().collect::<String>() == "distribution=\"phoenix\"")
        {
            continue;
        }
        return fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let v = e
                    .file_name()
                    .to_str()?
                    .strip_prefix("phoenix-")?
                    .split('.')
                    .map(str::parse::<u32>)
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?;
                (v.len() == 3 && p.join("Discord.exe").is_file()).then_some((v, p))
            })
            .max()
            .map(|(_, p)| p);
    }
    None
}
pub fn needs() -> bool {
    enabled()
        && home().join("phoenix-profile.txt").exists()
        && phoenix().is_some_and(|p| !p.join("Discord.exe.soundspace-original.exe").exists())
}
fn powershell() -> Command {
    let mut c = Command::new(
        PathBuf::from(env::var_os("SystemRoot").unwrap())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    c.creation_flags(0x08000000).args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
    ]);
    c
}
pub fn checks(on: bool) -> Result<String> {
    let output = powershell()
        .env("SS_LAUNCHER", env::current_exe()?)
        .env("SS_LINK", link())
        .env("SS_ENABLE", if on { "1" } else { "0" })
        .args(["-Command", include_str!("checks.ps1")])
        .output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
pub fn patch(op: &str, s: &Value) -> Result<Value> {
    let mut c = powershell();
    c.arg("-File")
        .arg(root().join("Manage-Sounds.ps1"))
        .args(["-Mode", op]);
    let id = format!(
        "{:032x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    );
    let path = home().join("profiles").join(&id);
    if op == "Apply" {
        packs::collect(s, Some(&path))?;
        c.arg("-PackPath").arg(&path);
    }
    let o = c.output()?;
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    ensure!(o.status.success(), "{log}");
    let profile = home().join("phoenix-profile.txt");
    let native = log.contains("Phoenix Apply OK");
    if native {
        fs::write(profile, id)?
    } else if op == "Restore" && log.contains("Phoenix:") && profile.exists() {
        fs::remove_file(profile)?
    }
    Ok(json!({"log":log,"offer":native&&!enabled()&&!home().join("skip-phoenix-offer").exists()}))
}
