#![windows_subsystem = "windows"]
mod packs;
mod system;
mod ui;
mod workshop;
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use eframe::egui;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
fn root() -> PathBuf {
    env::current_exe().unwrap().parent().unwrap().to_owned()
}
fn home() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap()).join(r"DiscordTeamSpeakSounds\launcher")
}
fn txt<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn save(s: &Value) -> Result<()> {
    let path = home().join("native-settings.json");
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_vec(s)?)?;
    fs::rename(temp, path)?;
    Ok(())
}
fn load() -> Result<Value> {
    fs::create_dir_all(home())?;
    let mut s = json!({"language":"RU","enabled":{},"files":{}});
    for name in ["native-settings.json", "modern-settings.json"] {
        let p = home().join(name);
        if p.exists() {
            s = serde_json::from_slice(&fs::read(p)?)?;
            break;
        }
    }
    ensure!(s.is_object(), "Settings invalid");
    if !s["enabled"].is_object() {
        s["enabled"] = json!({})
    }
    if s["files"].is_object() {
        for k in packs::KEYS {
            let f = txt(&s["files"], k);
            if !f.is_empty() && !Path::new(f).is_file() {
                if let Some(i) = ["TeamSpeak Female", "TeamSpeak Male", "Classic Clicks"]
                    .iter()
                    .position(|v| *v == txt(&s, "name"))
                {
                    let pack = packs::preset(i)?;
                    s["files"][k] = pack["files"][k].clone();
                } else {
                    s["files"][k] = Value::Null;
                    s["enabled"][k] = json!(false);
                }
            }
        }
    }
    if !s["files"].is_object() {
        packs::select(&mut s, packs::preset(0)?)
    }
    if s["files"] == json!({}) {
        packs::select(&mut s, packs::preset(0)?)
    }
    if txt(&s, "server").is_empty() {
        s["server"] = serde_json::from_str::<Value>(include_str!("service.json"))?["url"].clone()
    }
    Ok(s)
}
fn job(op: &str, q: Value, s: &mut Value) -> Result<Value> {
    match op {
        "Apply" | "Status" | "Restore" => return system::patch(op, s),
        "checks" => {
            let on = q == true;
            let status = system::checks(on)?;
            if !on {
                fs::write(home().join("skip-phoenix-offer"), "1")?
            }
            s["task"] = json!(status);
            save(s)?;
            return Ok(json!(status));
        }
        "preset" | "sample" => {
            let p = packs::preset(q.as_u64().context("Index")? as _)?;
            if op == "sample" {
                return packs::preview(&p);
            }
            packs::select(s, p)
        }
        "recover" => packs::select(s, packs::recover()?),
        "play" => return packs::audio(Path::new(txt(&s["files"], q.as_str().unwrap_or("")))),
        "choose" => {
            let k = packs::key(q.as_str().unwrap_or(""))?;
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Audio", &["wav", "mp3"])
                .pick_file()
            {
                let (b, ext) = packs::read_audio(&p)?;
                let d = home().join("custom").join(hash(&b));
                fs::create_dir_all(&d)?;
                let path = d.join(format!("{k}.{ext}"));
                fs::write(&path, b)?;
                s["files"][k] = json!(path);
                s["enabled"][k] = json!(true);
                s["name"] = json!("Custom");
            }
        }
        "import" => {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("SoundSpace", &["dspack"])
                .pick_file()
            {
                ensure!(p.metadata()?.len() < 75 * 1024 * 1024, "75 MB max");
                packs::select(s, packs::unpack(fs::read(p)?)?)
            }
        }
        "export" => {
            let b = packs::collect(s, None)?;
            if let Some(p) = rfd::FileDialog::new()
                .set_file_name("SoundSpace.dspack")
                .add_filter("SoundSpace", &["dspack"])
                .save_file()
            {
                ensure!(p.extension().is_some_and(|x| x == "dspack"), "Use .dspack");
                fs::write(p, b)?
            }
        }
        _ => return workshop::run(op, &q, s),
    }
    save(s)?;
    Ok(Value::Null)
}
fn start() -> Result<()> {
    let arg = env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "--remove-checks" => {
            system::checks(false)?;
            return Ok(());
        }
        "--check-phoenix" if !system::needs() => return Ok(()),
        "--validate-pack" => {
            packs::unpack(fs::read(env::args_os().nth(2).context("pack")?)?)?;
            return Ok(());
        }
        _ => {}
    }
    let s = load()?;
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("assets/soundspace.png"))?;
    let opt = eframe::NativeOptions {
        centered: true,
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_decorations(false)
            .with_inner_size([940., 632.])
            .with_min_inner_size([810., 540.]),
        ..Default::default()
    };
    eframe::run_native(
        "SoundSpace",
        opt,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, s)))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
fn main() {
    if let Err(e) = start() {
        if env::args().len() == 1 {
            rfd::MessageDialog::new()
                .set_title("SoundSpace")
                .set_description(e.to_string())
                .show();
        }
        std::process::exit(1)
    }
}
