use super::*;
use std::{
    collections::VecDeque,
    process::Stdio,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
    sync::mpsc,
    time::{sleep, timeout},
};
fn ff() -> Command {
    let mut c = Command::new("ffmpeg");
    c.kill_on_drop(true)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
        .stdin(Stdio::null());
    for (k, _) in env::vars_os() {
        let key = k.to_string_lossy();
        if key.ends_with("_TOKEN")
            || key.starts_with("HUB_")
            || key.ends_with("_URL")
            || key == "OBS_PASSWORD"
        {
            c.env_remove(k);
        }
    }
    c
}
fn synthetic(c: &mut Command, test: bool, realtime: bool) {
    if realtime {
        c.arg("-re");
    }
    c.args([
        "-f",
        "lavfi",
        "-i",
        if test {
            "testsrc2=s=640x360:r=30"
        } else {
            "color=c=0x102032:s=640x360:r=30"
        },
        "-f",
        "lavfi",
        "-i",
        if test {
            "sine=frequency=440:sample_rate=48000"
        } else {
            "anullsrc=r=48000:cl=stereo"
        },
    ]);
}
fn encode(c: &mut Command, p: &Profile, dual: bool) {
    let (w, h) = (p.width, p.height);
    c.args(["-map","0:v:0","-map",if dual {"1:a:0"}else{"0:a:0"},"-vf",&format!("fps={},scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},setsar=1,format=yuv420p",p.fps),"-c:v",&p.encoder,"-b:v",&format!("{}k",p.kbps),"-maxrate",&format!("{}k",p.kbps),"-bufsize",&format!("{}k",p.kbps*2),"-g",&p.fps.to_string(),"-bf","0","-force_key_frames","expr:gte(t,n_forced*1)","-threads","2"]);
    if p.encoder == "libx264" {
        c.args([
            "-preset",
            "veryfast",
            "-tune",
            "zerolatency",
            "-sc_threshold",
            "0",
        ]);
    }
    if p.encoder == "h264_videotoolbox" {
        c.args(["-realtime", "1", "-allow_sw", "0"]);
    }
    c.args(["-c:a", "aac", "-ac", "2", "-ar", "48000", "-b:a", "128k"]);
}
pub async fn benchmark(cfg: &Config) {
    let start = Instant::now();
    let mut tasks = vec![];
    for p in &cfg.profiles {
        let mut cmd = ff();
        synthetic(&mut cmd, true, false);
        encode(&mut cmd, p, true);
        let mut child = cmd.args(["-t", "10", "-f", "null", "-"]).spawn().unwrap();
        tasks.push(tokio::spawn(async move {
            child.wait().await.unwrap().success()
        }));
    }
    let mut ok = true;
    for (p, t) in cfg.profiles.iter().zip(tasks) {
        let passed = t.await.unwrap();
        ok &= passed;
        println!("{}: {}", p.name, passed);
    }
    println!("10s parallel in {:.2}s", start.elapsed().as_secs_f32());
    if !ok {
        std::process::exit(1)
    }
}
async fn slate(p: &Profile, file: &str) -> Vec<u8> {
    let mut c = ff();
    if file.is_empty() {
        synthetic(&mut c, false, false)
    } else {
        c.args(["-stream_loop", "-1", "-i", file]);
    }
    encode(&mut c, p, file.is_empty());
    let out = c
        .args(["-t", "1", "-muxdelay", "0", "-f", "mpegts", "pipe:1"])
        .output()
        .await
        .expect("FFmpeg");
    assert!(
        out.status.success() && !out.stdout.is_empty(),
        "Fallback encoding failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}
type Packet = Arc<Vec<u8>>;
fn timestamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}
async fn worker(
    h: Hub,
    key: String,
    url: String,
    mut packets: mpsc::Receiver<Packet>,
    generation: u64,
) {
    let sim = h.cfg.simulation;
    let mut reconnects = 0;
    loop {
        if h.ctl.borrow().generation != generation || packets.is_closed() {
            return;
        }
        let mut cmd = ff();
        cmd.args([
            "-re",
            "-analyzeduration",
            "200000",
            "-probesize",
            "100000",
            "-f",
            "mpegts",
            "-i",
            "pipe:0",
            "-map",
            "0:v",
            "-map",
            "0:a",
            "-c:v",
            "copy",
            "-af",
            "aresample=async=1:min_hard_comp=0.005",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-flush_packets",
            "1",
        ]);
        if sim {
            cmd.args(["-f", "mpegts", &format!("runtime/{key}-{}.ts", timestamp())]);
        } else {
            cmd.args([
                "-rw_timeout",
                "5000000",
                "-f",
                if url.starts_with("srt://") {
                    "mpegts"
                } else {
                    "flv"
                },
                &url,
            ]);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut n = 0u64;
        h.stat(&key, json!({"status":"starting","reconnects":reconnects}));
        while let Some(data) = packets.recv().await {
            if h.ctl.borrow().generation != generation {
                return;
            }
            if !matches!(
                timeout(Duration::from_secs(2), input.write_all(&data)).await,
                Ok(Ok(()))
            ) {
                break;
            }
            n += data.len() as u64;
            h.stat(
                &key,
                json!({"status":"feeding","bytes":n,"reconnects":reconnects}),
            );
        }
        drop(child);
        reconnects += 1;
        h.stat(&key, json!({"status":"retry","reconnects":reconnects}));
        sleep(Duration::from_secs(1 << reconnects.min(4))).await;
        while packets.try_recv().is_ok() {}
    }
}
async fn ingest(h: Hub, p: Profile, tx: mpsc::Sender<(Instant, Vec<u8>)>) {
    let prefix = format!("runtime/part-{}-{}", p.name, timestamp());
    let mut cmd = ff();
    if h.cfg.simulation {
        synthetic(&mut cmd, true, true)
    } else if h.cfg.direct_srt {
        cmd.args(["-i", &env::var("HUB_SRT_URL").unwrap()]);
    } else {
        cmd.args([
            "-rtsp_transport",
            "tcp",
            "-timeout",
            "5000000",
            "-i",
            "rtsp://127.0.0.1:8554/program",
        ]);
    }
    encode(&mut cmd, &p, h.cfg.simulation);
    let Ok(mut child) = cmd
        .args([
            "-f",
            "segment",
            "-segment_time",
            "1",
            "-muxdelay",
            "0",
            "-segment_format",
            "mpegts",
            "-segment_list_type",
            "flat",
            "-segment_list",
            "pipe:1",
            "-segment_wrap",
            "5",
            &format!("{prefix}-%d.ts"),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    struct Parts(String);
    impl Drop for Parts {
        fn drop(&mut self) {
            for j in 0..5 {
                let _ = fs::remove_file(format!("{}-{j}.ts", self.0));
            }
        }
    }
    let _parts = Parts(prefix.clone());
    let mut i = 0;
    while let Ok(Ok(Some(_))) = timeout(Duration::from_secs(8), lines.next_line()).await {
        let path = format!("{prefix}-{}.ts", i % 5);
        i += 1;
        if let Ok(bytes) = tokio::fs::read(&path).await {
            let _ = tokio::fs::remove_file(path).await;
            if tx.send((Instant::now(), bytes)).await.is_err() {
                break;
            }
        }
    }
}
pub fn targets(h: &Hub, p: &Profile) -> Vec<(String, String)> {
    if h.cfg.simulation {
        return vec![(format!("test-{}", p.name), String::new())];
    }
    p.targets
        .iter()
        .filter_map(|k| {
            env::var(k)
                .ok()
                .filter(|v| {
                    ["rtmps://", "rtmp://", "srt://"]
                        .iter()
                        .any(|s| v.starts_with(s))
                })
                .map(|v| (k.clone(), v))
        })
        .collect()
}
async fn pipeline(h: Hub, p: Profile, blank: Vec<u8>, backup: Vec<Vec<u8>>) {
    let mut rx = h.ctl.subscribe();
    let name = format!("profile-{}", p.name);
    let mut retry = 0u32;
    loop {
        let c = rx.borrow_and_update().clone();
        if !c.armed {
            h.stat(&name, json!({"mode":"idle"}));
            let _ = rx.changed().await;
            continue;
        }
        let mut outputs = vec![];
        for (key, url) in targets(&h, &p) {
            let (tx, r) = mpsc::channel(2);
            let task = tokio::spawn(worker(h.clone(), key.clone(), url, r, c.generation));
            outputs.push((tx, task, key));
        }
        let mut queue = VecDeque::new();
        let mut bytes = 0usize;
        let mut clock = ts::Clock::default();
        let (source, mut frames) = mpsc::channel(3);
        let mut reader: Option<tokio::task::JoinHandle<()>> = None;
        let mut next = Instant::now();
        let mut good = 0;
        let mut fallback = 0;
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut file = None;
        loop {
            let state = rx.borrow_and_update().clone();
            if state.generation != c.generation {
                break;
            }
            let camera = h.cfg.simulation
                || h.cfg.direct_srt
                || h.stats
                    .lock()
                    .unwrap()
                    .get("camera")
                    .and_then(Value::as_bool)
                    == Some(true);
            if !camera && !state.locked {
                if let Some(task) = reader.take() {
                    task.abort()
                }
                good = 0;
            }
            if (camera || state.locked)
                && !c.privacy
                && !c.safe
                && !state.outage
                && reader.is_none()
                && Instant::now() >= next
                && h.space()
            {
                reader = Some(tokio::spawn(ingest(h.clone(), p.clone(), source.clone())));
            }
            tokio::select! {
            biased;
            _=rx.changed()=>{if rx.borrow().outage{if let Some(task)=reader.take(){task.abort()}good=0;}continue},
            Some((at,data))=frames.recv()=>{
            if state.outage{continue}
            if h.cfg.profiles[0].name == p.name && (h.cfg.simulation || h.cfg.direct_srt) {
                *h.input.lock().unwrap() = Some((c.generation, Arc::new(data.clone())));
            }
            good+=1;retry=0;
            bytes+=data.len();queue.push_back((at,data));
            while bytes>256*1024*1024{bytes-=queue.pop_front().unwrap().1.len();}
            continue
            }
            _=interval.tick()=>{}
            }
            if reader.as_ref().is_some_and(|x| x.is_finished()) {
                reader.take();
                if h.cfg.profiles[0].name == p.name {
                    h.input.lock().unwrap().take();
                }
                retry = (retry + 1).min(4);
                next = Instant::now() + Duration::from_secs(1 << retry);
                good = 0;
            }
            let age = Duration::from_secs(h.cfg.delay);
            let mut ready = None;
            while queue.front().is_some_and(|(t, _)| t.elapsed() >= age) {
                let (t, v) = queue.pop_front().unwrap();
                bytes -= v.len();
                if t.elapsed() < age + Duration::from_secs(2) {
                    ready = Some(v);
                    break;
                }
            }
            let (mode, data) = if c.privacy {
                ("privacy", blank.clone())
            } else if c.safe {
                ("safe", blank.clone())
            } else if let Some(v) = ready.filter(|_| good >= 2 || !queue.is_empty()) {
                fallback = 0;
                ("program", v)
            } else {
                let b = backup[fallback % backup.len()].clone();
                fallback += 1;
                ("backup", b)
            };
            let Some(data) = clock.rebase(data) else {
                continue;
            };
            if h.ctl.borrow().generation != c.generation {
                break;
            }
            let data = Arc::new(data);
            if p.name == h.cfg.profiles[0].name {
                *h.preview.lock().unwrap() = Some((c.generation, data.clone()));
            }
            for (tx, _, key) in &outputs {
                if !h.cfg.simulation || h.space() {
                    if tx.try_send(data.clone()).is_err() {
                        let mut stats = h.stats.lock().unwrap();
                        let target = stats.entry(key.clone()).or_insert_with(|| json!({}));
                        target["status"] = json!("congested");
                    }
                }
            }
            h.stat(&name,json!({"mode":mode,"buffer":queue.len(),"kbps":data.len()*8/1000,"attempt":retry,"epoch":c.generation,"targets":outputs.len()}));
            if h.cfg.record_program && h.space() && !c.privacy {
                if clock.seconds % 300 == 1 {
                    file = tokio::fs::File::create(format!(
                        "runtime/program-{}-{}.ts",
                        p.name,
                        timestamp()
                    ))
                    .await
                    .ok();
                }
                if let Some(f) = &mut file {
                    if f.write_all(&data).await.is_err() {
                        file = None;
                        h.stat("disk_error", json!(true));
                    }
                }
            } else {
                file = None
            }
        }
        for (_, task, key) in outputs {
            task.abort();
            h.stat(&key, json!({"status":"stopped"}));
        }
        if h.cfg.profiles[0].name == p.name {
            h.input.lock().unwrap().take();
            h.preview.lock().unwrap().take();
        }
        if let Some(task) = reader {
            task.abort()
        }
    }
}
async fn clean(h: Hub) {
    let mut rx = h.ctl.subscribe();
    loop {
        let c = rx.borrow_and_update().clone();
        if c.armed && !c.privacy && !c.safe && h.space() {
            let mut cmd = ff();
            let mut child = cmd
                .args([
                    "-rtsp_transport",
                    "tcp",
                    "-timeout",
                    "5000000",
                    "-i",
                    "rtsp://127.0.0.1:8554/camera",
                    "-map",
                    "0:v",
                    "-map",
                    "0:a",
                    "-c",
                    "copy",
                    "-f",
                    "segment",
                    "-segment_time",
                    "300",
                    &format!("runtime/clean-{}-%05d.ts", timestamp()),
                ])
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            loop {
                tokio::select! {_=rx.changed()=>break,_=child.wait()=>break,_=sleep(Duration::from_secs(2))=>if !h.space(){break}}
            }
            drop(child);
        }
        tokio::select! {_=rx.changed()=>{},_=sleep(Duration::from_secs(2))=>{}}
    }
}
pub async fn launch(h: &Hub) {
    for f in fs::read_dir("runtime").unwrap().flatten() {
        let s = f.file_name();
        let s = s.to_string_lossy();
        if s.starts_with("part-") && s.ends_with(".ts") {
            let _ = fs::remove_file(f.path());
        }
    }
    for p in &h.cfg.profiles {
        let blank = slate(p, "").await;
        let backup = if h.cfg.backup.is_empty() {
            vec![blank.clone()]
        } else {
            prepare(p, &h.cfg.backup).await
        };
        tokio::spawn(pipeline(h.clone(), p.clone(), blank, backup));
    }
    if h.cfg.record_clean && !h.cfg.simulation {
        tokio::spawn(clean(h.clone()));
    }
}
async fn prepare(p: &Profile, path: &str) -> Vec<Vec<u8>> {
    let mut cmd = ff();
    cmd.args(["-stream_loop", "-1", "-i", path]);
    encode(&mut cmd, p, false);
    let pattern = format!("runtime/part-{}-fallback-%d.ts", p.name);
    assert!(
        cmd.args([
            "-t",
            "30",
            "-f",
            "segment",
            "-segment_time",
            "1",
            "-muxdelay",
            "0",
            "-segment_format",
            "mpegts",
            &pattern
        ])
        .status()
        .await
        .unwrap()
        .success()
    );
    (0..30)
        .map(|i| {
            let f = pattern.replace("%d", &i.to_string());
            let v = fs::read(&f).unwrap();
            fs::remove_file(f).unwrap();
            v
        })
        .collect()
}
pub async fn preview(
    State(h): State<Hub>,
    Path(format): Path<String>,
    headers: HeaderMap,
) -> Result<impl axum::response::IntoResponse, Error> {
    let r = role(&headers)?;
    let _permit = h
        .slots
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let input = format == "input";
    if input && (!matches!(r, "OWNER" | "PRODUCER") || !(h.cfg.simulation || h.cfg.direct_srt)) {
        return Err(StatusCode::FORBIDDEN);
    }
    let (epoch, data) = (if input { &h.input } else { &h.preview })
        .lock()
        .unwrap()
        .clone()
        .ok_or(StatusCode::NOT_FOUND)?;
    let allowed = || {
        let c = h.ctl.borrow();
        c.armed && !c.privacy && c.generation == epoch && (!input || (!c.outage && !c.safe))
    };
    if !allowed() {
        return Err(StatusCode::NOT_FOUND);
    }
    let mut cmd = ff();
    cmd.args(["-f", "mpegts", "-i", "pipe:0"]);
    let mime = match format.as_str() {
        "input" | "image" => {
            cmd.args(["-frames:v", "1", "-vf", "scale=480:-2", "-f", "mjpeg"]);
            "image/jpeg"
        }
        "audio" if r != "VIEWER" => {
            cmd.args(["-vn", "-ac", "1", "-f", "wav"]);
            "audio/wav"
        }
        _ => return Err(StatusCode::FORBIDDEN),
    };
    let mut child = cmd
        .arg("pipe:1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let mut stdin = child.stdin.take().unwrap();
    tokio::spawn(async move {
        let _ = stdin.write_all(&data).await;
    });
    let out = timeout(Duration::from_secs(3), child.wait_with_output())
        .await
        .ok()
        .and_then(Result::ok)
        .filter(|v| v.status.success() && allowed())
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((
        [("Content-Type", mime), ("Cache-Control", "no-store")],
        out.stdout,
    ))
}
