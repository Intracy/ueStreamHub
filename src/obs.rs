use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use tokio_tungstenite::{connect_async, tungstenite::Message};
async fn rpc(port: u16, scene: Option<&str>, shot: bool) -> Option<String> {
    let (mut ws, _) = connect_async(format!("ws://127.0.0.1:{port}")).await.ok()?;
    let hello: Value = serde_json::from_str(ws.next().await?.ok()?.to_text().ok()?).ok()?;
    let mut d = json!({"rpcVersion":1,"eventSubscriptions":0});
    if let Some(auth) = hello["d"].get("authentication") {
        let secret = STANDARD.encode(Sha256::digest(
            env::var("OBS_PASSWORD").ok()? + auth["salt"].as_str()?,
        ));
        d["authentication"] =
            json!(STANDARD.encode(Sha256::digest(secret + auth["challenge"].as_str()?)));
    }
    ws.send(Message::text(json!({"op":1,"d":d}).to_string()))
        .await
        .ok()?;
    let id: Value = serde_json::from_str(ws.next().await?.ok()?.to_text().ok()?).ok()?;
    if id["op"] != 2 {
        return None;
    }
    let req = if shot {
        "GetSourceScreenshot"
    } else if scene.is_some() {
        "SetCurrentProgramScene"
    } else {
        "GetCurrentProgramScene"
    };
    let args = if shot {
        json!({"sourceName":scene,"imageFormat":"jpg","imageWidth":640,"imageCompressionQuality":76})
    } else {
        json!({"sceneName":scene})
    };
    ws.send(Message::text(
        json!({"op":6,"d":{"requestId":"hub","requestType":req,"requestData":args}}).to_string(),
    ))
    .await
    .ok()?;
    let result: Value = serde_json::from_str(ws.next().await?.ok()?.to_text().ok()?).ok()?;
    if result["d"]["requestStatus"]["result"] != true {
        return None;
    }
    if shot {
        return Some(
            result["d"]["responseData"]["imageData"]
                .as_str()?
                .to_owned(),
        );
    }
    Some(
        scene
            .or_else(|| result["d"]["responseData"]["currentProgramSceneName"].as_str())?
            .to_owned(),
    )
}
pub async fn change(h: &Hub, s: &str) -> bool {
    tokio::time::timeout(Duration::from_secs(3), rpc(h.cfg.obs_port, Some(s), false))
        .await
        .ok()
        .flatten()
        .is_some()
}
fn metrics(data: &str) -> Value {
    let mut counts = BTreeMap::new();
    for l in data
        .lines()
        .filter(|x| x.contains("path=\"camera\"") && x.contains("state=\"publish\""))
    {
        let name = l.split('{').next().unwrap_or("");
        if name.starts_with("srt_conns_packets_") || name.starts_with("srt_conns_bytes_") {
            if let Some(n) = l
                .split_whitespace()
                .last()
                .and_then(|s| s.parse::<f64>().ok())
            {
                *counts.entry(name).or_insert(0.0) += n;
            }
        }
    }
    json!(counts)
}
pub async fn camera(h: Hub) {
    let mut previous = None;
    let mut ok = 0;
    let mut misses = 0;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    loop {
        let text = async {
            client
                .get(&h.cfg.metrics)
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?
                .text()
                .await
                .ok()
        }
        .await;
        let current = text.as_deref().and_then(camera_bytes);
        let bps = match (previous, current) {
            (Some((value, at)), Some(n)) if n > value => {
                Some((n - value) as f64 / std::time::Instant::elapsed(&at).as_secs_f64() * 8.0)
            }
            _ => None,
        };
        previous = current.map(|v| (v, std::time::Instant::now()));
        if bps.is_some() {
            ok += 1;
            misses = 0;
        } else {
            ok = 0;
            misses += 1;
        }
        if ok >= 3 {
            h.stat("camera", json!(true));
        }
        if misses >= 3 {
            h.stat("camera", json!(false));
        }
        h.stat("camera_bps", json!(bps));
        h.stat("srt", text.as_deref().map(metrics).unwrap_or(Value::Null));
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
fn camera_bytes(text: &str) -> Option<u64> {
    text.lines()
        .find(|l| {
            (l.starts_with("paths_inbound_bytes{") || l.starts_with("paths_bytes_received{"))
                && l.contains("name=\"camera\"")
        })?
        .split_whitespace()
        .last()?
        .parse::<f64>()
        .ok()
        .map(|n| n as u64)
}
pub async fn poll(h: Hub) {
    loop {
        let scene = tokio::time::timeout(Duration::from_secs(2), rpc(h.cfg.obs_port, None, false))
            .await
            .ok()
            .flatten();
        h.stat("scene", json!(scene));
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}
#[test]
fn parse_metrics() {
    let sample = r#"paths_inbound_bytes{name="camera",state="ready"} 3.2e5
srt_conns_packets_received{path="camera",state="publish"} 125"#;
    assert_eq!(camera_bytes(sample), Some(320000));
    assert_eq!(metrics(sample)["srt_conns_packets_received"], 125.0);
}

pub async fn preview(
    State(h): State<Hub>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl axum::response::IntoResponse, Error> {
    let scene = body["name"].as_str().ok_or(StatusCode::BAD_REQUEST)?;
    if !matches!(role(&headers)?, "OWNER" | "PRODUCER")
        || h.cfg.simulation
        || h.cfg.direct_srt
        || !h.cfg.scenes.iter().any(|s| s == scene)
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let epoch = h.ctl.borrow().generation;
    let permitted = || {
        let c = h.ctl.borrow();
        !c.privacy && !c.safe && c.generation == epoch
    };
    if !permitted() {
        return Err(StatusCode::CONFLICT);
    }
    let _permit = h
        .slots
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let encoded = tokio::time::timeout(
        Duration::from_secs(3),
        rpc(h.cfg.obs_port, Some(scene), true),
    )
    .await
    .ok()
    .flatten()
    .filter(|_| permitted())
    .ok_or(StatusCode::BAD_GATEWAY)?;
    let jpg = STANDARD
        .decode(encoded.split_once(',').ok_or(StatusCode::BAD_GATEWAY)?.1)
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok((
        [
            ("Content-Type", "image/jpeg"),
            ("Cache-Control", "no-store"),
        ],
        jpg,
    ))
}
