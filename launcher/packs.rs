use super::*;
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

pub const KEYS: [&str; 7] = [
    "mute",
    "unmute",
    "deafen",
    "undeafen",
    "user_join",
    "user_leave",
    "disconnect",
];
pub const PRESETS: [&str; 3] = ["teamspeak-female", "teamspeak-male", "classic-clicks"];
pub fn key(s: &str) -> Result<&str> {
    ensure!(KEYS.contains(&s), "Unknown event");
    Ok(s)
}
fn valid(b: &[u8], ext: &str) -> Result<()> {
    ensure!(
        (12..=10 * 1024 * 1024).contains(&b.len()),
        "Audio: 10 MB max"
    );
    ensure!(
        match ext {
            "wav" => b.starts_with(b"RIFF") && &b[8..12] == b"WAVE",
            "mp3" => b.starts_with(b"ID3") || b[0] == 255 && b[1] & 224 == 224,
            _ => false,
        },
        "Invalid WAV/MP3"
    );
    Ok(())
}
pub fn read_audio(p: &Path) -> Result<(Vec<u8>, String)> {
    ensure!(p.metadata()?.len() <= 10 * 1024 * 1024, "Audio: 10 MB max");
    let b = fs::read(p)?;
    let ext = p
        .extension()
        .context("Missing extension")?
        .to_string_lossy()
        .to_lowercase();
    valid(&b, &ext)?;
    Ok((b, ext))
}
fn mime(ext: &str) -> &'static str {
    if ext == "wav" {
        "audio/wav"
    } else {
        "audio/mpeg"
    }
}
pub fn audio(p: &Path) -> Result<Value> {
    read_audio(p)?;
    Ok(json!(p))
}
pub fn unpack(data: Vec<u8>) -> Result<Value> {
    ensure!(data.len() < 75 * 1024 * 1024, "Pack too large");
    let dir = home().join("rust-packs").join(hash(&data));
    let mut zip = ZipArchive::new(Cursor::new(data))?;
    ensure!(zip.len() <= 16, "Invalid pack");
    let m: Value = serde_json::from_reader(zip.by_name("pack.json")?.take(65536))?;
    ensure!(
        m["schemaVersion"] == 1 && (1..=80).contains(&txt(&m, "name").chars().count()),
        "Invalid pack metadata"
    );
    let mut files = json!({});
    fs::create_dir_all(&dir)?;
    for (k, s) in m["sounds"].as_object().context("No sounds")? {
        key(k)?;
        let file = txt(s, "file");
        let ext = if file == format!("{k}.wav") {
            "wav"
        } else {
            ensure!(file == format!("{k}.mp3"), "Invalid filename");
            "mp3"
        };
        ensure!(s["mime"] == mime(ext), "Invalid MIME");
        let mut b = vec![];
        zip.by_name(&format!("sounds/{file}"))?
            .take(10485761)
            .read_to_end(&mut b)?;
        valid(&b, ext)?;
        let path = dir.join(file);
        if !path.exists() || fs::read(&path)? != b {
            fs::write(&path, b)?
        }
        files[k] = json!(path);
    }
    ensure!(files != json!({}), "Empty pack");
    Ok(json!({"name":m["name"],"files":files}))
}
pub fn preset(i: usize) -> Result<Value> {
    unpack(fs::read(root().join("presets").join(format!(
        "{}.dspack",
        PRESETS.get(i).context("Unknown pack")?
    )))?)
}
pub fn select(s: &mut Value, p: Value) {
    s["name"] = p["name"].clone();
    s["files"] = p["files"].clone();
    for k in KEYS {
        s["enabled"][k] = json!(s["files"][k].is_string())
    }
}
pub fn preview(p: &Value) -> Result<Value> {
    for k in [
        "deafen",
        "mute",
        "unmute",
        "undeafen",
        "user_join",
        "user_leave",
        "disconnect",
    ] {
        if let Some(file) = p["files"][k].as_str() {
            return audio(Path::new(file));
        }
    }
    bail!("Empty pack")
}
pub fn collect(s: &Value, dir: Option<&Path>) -> Result<Vec<u8>> {
    let mut map = json!({});
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    let opt = SimpleFileOptions::default();
    if let Some(d) = dir {
        fs::create_dir_all(d.join("sounds"))?
    }
    for k in KEYS {
        if s["enabled"][k] != true {
            continue;
        }
        let (b, x) = read_audio(Path::new(txt(&s["files"], k)))?;
        let f = format!("{k}.{x}");
        map[k] = json!({"file":f,"mime":mime(&x)});
        if let Some(d) = dir {
            fs::write(d.join("sounds").join(f), b)?
        } else {
            zip.start_file(format!("sounds/{f}"), opt)?;
            zip.write_all(&b)?
        }
    }
    ensure!(map != json!({}), "Select at least one sound");
    if let Some(d) = dir {
        fs::write(d.join("sounds.json"), map.to_string())?;
        return Ok(vec![]);
    }
    ensure!(
        (1..=80).contains(&txt(s, "name").trim().chars().count()),
        "Name: 1–80"
    );
    zip.start_file("pack.json", opt)?;
    zip.write_all(json!({"schemaVersion":1,"name":s["name"],"author":"Community","description":"","sounds":map}).to_string().as_bytes())?;
    Ok(zip.finish()?.into_inner())
}
pub fn recover() -> Result<Value> {
    let id = fs::read_to_string(home().join("phoenix-profile.txt"))?;
    ensure!(
        id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid profile"
    );
    let d = home().join("profiles").join(id);
    let m: Value = serde_json::from_slice(&fs::read(d.join("sounds.json"))?)?;
    let mut files = json!({});
    for k in KEYS {
        let f = txt(&m[k], "file");
        if f == format!("{k}.wav") || f == format!("{k}.mp3") {
            let path = d.join("sounds").join(f);
            read_audio(&path)?;
            files[k] = json!(path)
        }
    }
    Ok(json!({"files":files,"name":"Phoenix"}))
}
