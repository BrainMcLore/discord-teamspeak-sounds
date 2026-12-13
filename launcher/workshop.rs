use super::*;
use std::io::Read;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
pub fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        pbData: bytes.as_ptr() as _,
        cbData: bytes.len() as _,
    };
    unsafe {
        let mut out = std::mem::zeroed();
        let ok = if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), 1, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), 1, &mut out)
        };
        ensure!(ok != 0, "Windows account key unavailable");
        let b = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Ok(b)
    }
}
fn request(s: &Value, method: &str, route: &str, auth: bool) -> Result<ureq::Request> {
    let base = txt(s, "server");
    let url = format!("{}{route}", base.trim_end_matches('/'));
    ensure!(url::Url::parse(&url)?.scheme() == "https", "HTTPS required");
    let mut req = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(std::time::Duration::from_secs(40))
        .build()
        .request(method, &url);
    if auth {
        let token = String::from_utf8(protect(&B64.decode(txt(s, "token"))?, false)?)?;
        ensure!(!token.is_empty(), "Sign in");
        req = req.set("Authorization", &format!("Bearer {token}"))
    }
    Ok(req)
}
fn response(r: Result<ureq::Response, ureq::Error>) -> Result<ureq::Response> {
    match r {
        Ok(r) => {
            ensure!(r.status() < 300, "Unexpected redirect");
            Ok(r)
        }
        Err(ureq::Error::Status(n, r)) => {
            let v: Value = serde_json::from_reader(r.into_reader().take(16384)).unwrap_or_default();
            bail!(
                "HTTP {n} · {}",
                v["error"]
                    .as_str()
                    .or(v["error"]["message"].as_str())
                    .unwrap_or("Request failed")
            )
        }
        Err(_) => bail!("Network error"),
    }
}
fn read(r: Result<ureq::Response, ureq::Error>) -> Result<Value> {
    Ok(serde_json::from_reader(
        response(r)?.into_reader().take(1024 * 1024),
    )?)
}
fn post(s: &Value, path: &str, body: Value) -> Result<Value> {
    read(request(s, "POST", path, false)?.send_json(body))
}
fn session(s: &mut Value, v: Value) -> Result<Value> {
    if v["pending"] == true {
        return Ok(v);
    }
    let t = txt(&v, "token");
    ensure!(!t.is_empty(), "Login failed");
    s["token"] = json!(B64.encode(protect(t.as_bytes(), true)?));
    s["username"] = v["user"]["username"].clone();
    save(s)?;
    Ok(json!(true))
}
fn id(q: &Value) -> Result<&str> {
    let v = txt(q, "id");
    ensure!(
        v.len() == 36 && v.bytes().all(|b| b.is_ascii_hexdigit() || b == 45),
        "Invalid pack ID"
    );
    Ok(v)
}
fn params(q: &Value, keys: &[&str]) -> String {
    let mut p = url::form_urlencoded::Serializer::new(String::new());
    for k in keys {
        p.append_pair(k, txt(q, k));
    }
    p.finish()
}
pub fn run(op: &str, q: &Value, s: &mut Value) -> Result<Value> {
    match op {
        "list" => read(
            request(
                s,
                "GET",
                &format!(
                    "/api/packs?{}",
                    params(q, &["q", "category", "sort", "cursor"])
                ),
                false,
            )?
            .call(),
        ),
        "mine" => read(request(s, "GET", "/api/me/packs", true)?.call()),
        "delete" => read(request(s, "DELETE", &format!("/api/packs/{}", id(q)?), true)?.call()),
        "publish" => {
            let mut current = s.clone();
            current["name"] = q["name"].clone();
            let b = packs::collect(&current, None)?;
            ensure!(b.len() <= 8388608, "8 MB max");
            read(
                request(
                    s,
                    "POST",
                    &format!(
                        "/api/packs?{}",
                        params(q, &["name", "description", "category"])
                    ),
                    true,
                )?
                .set("Content-Type", "application/octet-stream")
                .send_bytes(&b),
            )
        }
        "download" | "listen" => {
            let digest = txt(q, "sha256");
            ensure!(
                digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid checksum"
            );
            let file = home().join("downloads").join(format!("{digest}.dspack"));
            fs::create_dir_all(file.parent().unwrap())?;
            let mut b = fs::read(&file).unwrap_or_default();
            if hash(&b) != digest {
                b.clear();
                response(
                    request(s, "GET", &format!("/api/packs/{}/download", id(q)?), false)?.call(),
                )?
                .into_reader()
                .take(8388609)
                .read_to_end(&mut b)?;
                ensure!(hash(&b) == digest && b.len() <= 8388608, "SHA-256 mismatch");
                fs::write(file, &b)?
            }
            let p = packs::unpack(b)?;
            if op == "listen" {
                return packs::preview(&p);
            }
            packs::select(s, p);
            save(s)?;
            Ok(json!(true))
        }
        "github" => post(s, "/api/auth/github/start", json!({})),
        "poll" => session(
            s,
            post(s, "/api/auth/github/poll", json!({"flow":q["flow"]}))?,
        ),
        "legacy" => session(
            s,
            post(
                s,
                "/api/auth/login",
                json!({"username":q["email"],"password":q["password"]}),
            )?,
        ),
        "login" | "signup" | "reset" | "resend" => {
            let config = read(request(s, "GET", "/api/auth/providers", false)?.call())?;
            let key = txt(&config["email"], "apiKey");
            ensure!(!key.is_empty(), "Email disabled");
            let call = |action: &str, body: Value| {
                read(
                    ureq::post(&format!(
                        "https://identitytoolkit.googleapis.com/v1/accounts:{action}?key={key}"
                    ))
                    .timeout(std::time::Duration::from_secs(25))
                    .send_json(body),
                )
            };
            if op == "reset" {
                call(
                    "sendOobCode",
                    json!({"requestType":"PASSWORD_RESET","email":q["email"]}),
                )?;
                return Ok(json!(true));
            }
            let data = call(
                if op == "signup" {
                    "signUp"
                } else {
                    "signInWithPassword"
                },
                json!({"email":q["email"],"password":q["password"],"returnSecureToken":true}),
            )?;
            let token = &data["idToken"];
            if op != "login" {
                call(
                    "sendOobCode",
                    json!({"requestType":"VERIFY_EMAIL","idToken":token}),
                )?;
                return Ok(json!(true));
            }
            session(s, post(s, "/api/auth/firebase", json!({"idToken":token}))?)
        }
        _ => bail!("Unknown action"),
    }
}
