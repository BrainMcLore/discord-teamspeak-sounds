use std::{env, fs, path::Path};
fn frames(b: &[u8]) -> usize {
    let mut i = 0;
    while i + 4 <= b.len() && b[i] == 255 && b[i + 1] & 254 == 250 {
        let x = b[i + 2] as usize;
        let rate = [44100, 48000, 32000, 0][(x >> 2) & 3];
        let kb = [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
        ][x >> 4];
        if rate == 0 || kb == 0 {
            break;
        }
        let n = 144000 * kb / rate + ((x >> 1) & 1);
        if i + n > b.len() {
            break;
        }
        i += n;
    }
    i
}

use std::{io::Write, process::Command};
fn main() {
    let args: Vec<_> = env::args_os().collect();
    let mut b = fs::read(&args[1]).expect("Cannot read original");
    let dir = Path::new(&args[2]);
    let ff = Path::new(&args[4]);
    let ids: Vec<_> = b
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| (c == 73 && b[i..].starts_with(b"ID3")).then_some(i))
        .collect();
    let mut count = 0;
    for name in [
        "mute",
        "unmute",
        "deafen",
        "undeafen",
        "disconnect",
        "user_join",
        "user_leave",
    ] {
        let Some(input) = ["wav", "mp3"]
            .map(|ext| dir.join(format!("{name}.{ext}")))
            .into_iter()
            .find(|p| p.is_file())
        else {
            continue;
        };
        let mut slots = vec![];
        for prefix in ["", "winter_", "halloween_"] {
            let key = format!("sounds/{prefix}{name}.mp3");
            let mut hits = ids
                .iter()
                .copied()
                .filter(|&i| b[..i].ends_with(key.as_bytes()));
            let Some(pos) = hits.next() else {
                assert!(!prefix.is_empty(), "Missing {name}");
                continue;
            };
            assert!(hits.next().is_none(), "Ambiguous asset {name}");
            let data = &b[pos..];
            assert!(
                (2..=4).contains(&data[3]) && data[5] == 0 && data[6..10].iter().all(|&x| x < 128),
                "Unknown tag {name}"
            );
            let tag = 10
                + data[6..10]
                    .iter()
                    .fold(0usize, |v, &c| v * 128 + c as usize);
            let len = frames(&data[tag..]);
            assert!(len > 1024, "Unsupported asset {name}");
            slots.push(pos..pos + tag + len);
        }
        let limit = slots.iter().map(|r| r.len() - 10).min().unwrap();
        let mut replaced = false;
        for rate in [128, 112, 96, 80, 64, 56, 48, 40, 32] {
            let output = Command::new(&ff)
                .args([
                    "-nostdin",
                    "-v",
                    "error",
                    "-xerror",
                    "-protocol_whitelist",
                    "file",
                    "-f",
                    input.extension().unwrap().to_str().unwrap(),
                    "-i",
                ])
                .arg(&input)
                .args([
                    "-map",
                    "0:a:0",
                    "-map_metadata",
                    "-1",
                    "-ac",
                    "1",
                    "-ar",
                    "44100",
                    "-c:a",
                    "libmp3lame",
                    "-b:a",
                    &format!("{rate}k"),
                    "-write_xing",
                    "0",
                    "-id3v2_version",
                    "0",
                    "-f",
                    "mp3",
                    "-fs",
                    &(limit + 2048).to_string(),
                    "pipe:1",
                ])
                .output()
                .expect("Cannot run ffmpeg");
            let mp = output.stdout;
            assert!(
                output.status.success() && !mp.is_empty() && frames(&mp) == mp.len(),
                "Invalid audio: {name}"
            );
            if mp.len() > limit {
                continue;
            }
            for slot in &slots {
                let dst = &mut b[slot.clone()];
                dst.fill(0);
                let start = dst.len() - mp.len();
                dst[..4].copy_from_slice(b"ID3\x03");
                for j in 0..4 {
                    dst[9 - j] = (((start - 10) >> (7 * j)) & 127) as u8;
                }
                dst[start..].copy_from_slice(&mp);
            }
            println!("{name}: {rate} kbps, {} variants", slots.len());
            replaced = true;
            count += 1;
            break;
        }
        assert!(replaced, "Audio too long: {name}");
    }
    assert!(count > 0, "Empty pack");
    let mut out = fs::File::create_new(&args[3]).unwrap();
    out.write_all(&b).unwrap();
    out.sync_all().unwrap();
}
