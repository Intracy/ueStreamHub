mod chat;
mod media;
mod obs;
mod ts;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;
use tower_http::services::ServeDir;
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    name: String,
    width: u32,
    height: u32,
    fps: u32,
    kbps: u32,
    encoder: String,
    targets: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    simulation: bool,
    #[serde(default)]
    direct_srt: bool,
    delay: u64,
    profiles: Vec<Profile>,
    reserve_mb: u64,
    record_program: bool,
    record_clean: bool,
    backup: String,
    obs_port: u16,
    scenes: Vec<String>,
    metrics: String,
}
#[derive(Clone, Default, Serialize, Debug)]
struct Control {
    armed: bool,
    privacy: bool,
    safe: bool,
    locked: bool,
    outage: bool,
    generation: u64,
}
#[derive(Clone)]
struct Hub {
    cfg: Arc<Config>,
    ctl: watch::Sender<Control>,
    input: Arc<Mutex<Option<(u64, Arc<Vec<u8>>)>>>,
    preview: Arc<Mutex<Option<(u64, Arc<Vec<u8>>)>>>,
    chat: Arc<Mutex<std::collections::VecDeque<Value>>>,
    slots: Arc<tokio::sync::Semaphore>,
    stats: Arc<Mutex<BTreeMap<String, Value>>>,
    db: Arc<Mutex<Connection>>,
}
impl Hub {
    fn stat(&self, key: &str, v: Value) {
        self.stats.lock().unwrap().insert(key.into(), v);
    }
    fn space(&self) -> bool {
        fs2::available_space("runtime").unwrap_or(0) / 1048576 > self.cfg.reserve_mb
    }
    fn dump(&self, c: &Control) -> Value {
        let free = fs2::available_space("runtime").unwrap_or(0) / 1048576;
        json!({"state":c,"simulation":self.cfg.simulation,"delay":self.cfg.delay,"free":free,"stats":*self.stats.lock().unwrap(),"version":env!("CARGO_PKG_VERSION")})
    }
}
type Error = StatusCode;
fn role(headers: &HeaderMap) -> Result<&'static str, Error> {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    for r in ["OWNER", "PRODUCER", "MOD", "VIEWER"] {
        if token.len() >= 24 && env::var(format!("HUB_{r}")).as_deref() == Ok(token) {
            return Ok(r);
        }
    }
    Err(StatusCode::UNAUTHORIZED)
}
async fn status(State(h): State<Hub>, headers: HeaderMap) -> Result<Json<Value>, Error> {
    let r = role(&headers)?;
    let mut v = h.dump(&h.ctl.borrow());
    v["chat"] = json!(*h.chat.lock().unwrap());
    v["direct"] = json!(h.cfg.direct_srt);
    v["profiles"]=json!(h.cfg.profiles.iter().map(|p|json!({"id":p.name,"width":p.width,"height":p.height,"fps":p.fps,"kbps":p.kbps,"targets":media::targets(&h,p).iter().map(|x|&x.0).collect::<Vec<_>>()})).collect::<Vec<_>>());
    v["role"] = json!(r);
    v["scenes"] = if h.cfg.direct_srt {
        json!([])
    } else {
        json!(h.cfg.scenes)
    };
    Ok(Json(v))
}
async fn diagnostic(State(h): State<Hub>, headers: HeaderMap) -> Result<Json<Value>, Error> {
    if role(&headers)? != "OWNER" {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut d = h.dump(&h.ctl.borrow());
    d["stats"].as_object_mut().unwrap().remove("scene");
    d["os"] = json!(env::consts::OS);
    Ok(Json(d))
}
fn apply(c: &mut Control, r: &str, a: &str, sim: bool) -> Result<(), Error> {
    if r == "VIEWER"
        || (r == "MOD" && !matches!(a, "privacy" | "dump"))
        || (r == "PRODUCER" && matches!(a, "release" | "start" | "stop"))
    {
        return Err(StatusCode::FORBIDDEN);
    }
    match a {
        "start" if !c.armed && !c.privacy => c.armed = true,
        "stop" => c.armed = false,
        "privacy" | "dump" => c.privacy = true,
        "release" => c.privacy = false,
        "safe" => c.safe = true,
        "normal" => c.safe = false,
        "lock" => {
            c.locked = true;
            return Ok(());
        }
        "unlock" => {
            c.locked = false;
            return Ok(());
        }
        "outage" | "restore" if sim => {
            c.outage = a == "outage";
            return Ok(());
        }
        _ => return Err(StatusCode::CONFLICT),
    }
    c.generation += 1;
    Ok(())
}
async fn command(
    State(h): State<Hub>,
    Path(a): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, Error> {
    let r = role(&headers)?;
    let rev = body["generation"].as_u64();
    let emergency = matches!(a.as_str(), "privacy" | "dump" | "stop");
    if a == "start"
        && !h.cfg.simulation
        && h.cfg
            .profiles
            .iter()
            .all(|p| media::targets(&h, p).is_empty())
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    if a == "scene" {
        if !matches!(r, "OWNER" | "PRODUCER") {
            return Err(StatusCode::FORBIDDEN);
        }
        let c = h.ctl.borrow().clone();
        let s = body["name"].as_str().ok_or(StatusCode::BAD_REQUEST)?;
        if c.locked
            || c.privacy
            || c.safe
            || rev != Some(c.generation)
            || !h.cfg.scenes.iter().any(|x| x == s)
        {
            return Err(StatusCode::CONFLICT);
        }
        if h.cfg.simulation || h.cfg.direct_srt || !obs::change(&h, s).await {
            return Err(StatusCode::BAD_GATEWAY);
        }
    } else {
        let mut result = Ok(());
        h.ctl.send_if_modified(|c| {
            if !emergency && rev != Some(c.generation) {
                result = Err(StatusCode::CONFLICT);
                return false;
            }
            result = apply(c, r, &a, h.cfg.simulation);
            result.is_ok()
        });
        result?;
    }
    let c = h.ctl.borrow().clone();
    if h.db
        .lock()
        .unwrap()
        .execute(
            "INSERT INTO audit(role,action,privacy) VALUES(?,?,?)",
            rusqlite::params![r, a, c.privacy],
        )
        .is_err()
    {
        h.stat("audit_error", json!(true));
    }
    Ok(Json(json!(c)))
}
#[tokio::main]
async fn main() {
    let cfg: Config = serde_json::from_slice(
        &fs::read("config.json").expect("Copy config.example.json to config.json"),
    )
    .unwrap();
    assert!(cfg.delay <= 300 && !cfg.profiles.is_empty());
    if cfg.direct_srt && !cfg.simulation {
        assert_eq!(cfg.profiles.len(), 1, "Direct SRT supports one profile");
        assert!(!cfg.record_clean, "Clean recording requires MediaMTX");
        assert!(
            env::var("HUB_SRT_URL")
                .is_ok_and(|s| s.starts_with("srt://") && s.contains("mode=listener"))
        );
    }
    let mut ids = std::collections::HashSet::new();
    for p in &cfg.profiles {
        assert!(
            !p.name.is_empty()
                && p.name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
                && ids.insert(p.name.clone())
        );
        assert!((1..=60).contains(&p.fps) && (100..=50000).contains(&p.kbps));
        for t in &p.targets {
            assert!(t.ends_with("_URL") && ids.insert(t.clone()));
        }
    }
    if env::args().any(|v| v == "benchmark") {
        media::benchmark(&cfg).await;
        return;
    }
    assert!(
        env::var("HUB_OWNER").unwrap_or_default().len() >= 24,
        "Set HUB_OWNER (>=24 bytes)"
    );
    fs::create_dir_all("runtime").unwrap();
    let singleton = fs::File::create("runtime/instance").unwrap();
    fs2::FileExt::try_lock_exclusive(&singleton).expect("Already running");
    let db = Connection::open("runtime/state.db").unwrap();
    db.execute_batch("CREATE TABLE IF NOT EXISTS audit(id INTEGER PRIMARY KEY,at TEXT DEFAULT CURRENT_TIMESTAMP,role TEXT,action TEXT,privacy INTEGER);").unwrap();
    let privacy = db
        .query_row(
            "SELECT privacy FROM audit ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .expect("Cannot restore privacy state")
        .unwrap_or(false);
    let h = Hub {
        cfg: Arc::new(cfg),
        ctl: watch::channel(Control {
            privacy,
            ..Default::default()
        })
        .0,
        chat: Default::default(),
        input: Default::default(),
        preview: Default::default(),
        slots: Arc::new(tokio::sync::Semaphore::new(2)),
        stats: Default::default(),
        db: Arc::new(Mutex::new(db)),
    };
    media::launch(&h).await;
    if !h.cfg.simulation {
        chat::start(h.clone());
        tokio::spawn(obs::poll(h.clone()));
        if !h.cfg.direct_srt {
            tokio::spawn(obs::camera(h.clone()));
        }
    }
    let app = Router::new()
        .route("/api/scene-preview", post(obs::preview))
        .route("/api/status", get(status))
        .route("/api/preview/{format}", get(media::preview))
        .route("/api/diagnostic", get(diagnostic))
        .route("/api/control/{action}", post(command))
        .fallback_service(ServeDir::new("web/dist"))
        .with_state(h);
    let socket = tokio::net::TcpListener::bind("127.0.0.1:8787")
        .await
        .unwrap();
    println!("ueStreamHub http://127.0.0.1:8787");
    axum::serve(socket, app).await.unwrap();
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privacy_latches() {
        let mut c = Control::default();
        apply(&mut c, "MOD", "dump", false).unwrap();
        for a in ["start", "release", "stop", "normal"] {
            assert!(apply(&mut c, "MOD", a, false).is_err());
        }
        assert!(apply(&mut c, "OWNER", "start", false).is_err());
        assert!(c.privacy);
    }
    #[test]
    fn no_live_sim() {
        assert!(apply(&mut Control::default(), "OWNER", "outage", false).is_err());
    }
    #[test]
    fn viewer() {
        assert!(apply(&mut Control::default(), "VIEWER", "dump", true).is_err());
    }
}
