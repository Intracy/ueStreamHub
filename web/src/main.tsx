import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource/roboto/latin-400.css";
import "@fontsource/roboto/latin-500.css";
import "@fontsource/roboto-mono/latin-400.css";
import {
  MonitorPlay,
  CircleCheck,
  MessageSquare,
  Settings,
  Moon,
  Video,
  Server,
  Radio,
  Play,
  Shield,
  Lock,
  Volume2,
  Gauge,
  Bell,
  EyeOff,
  Wifi,
  Download,
  LogOut,
  Activity,
  Timer,
  RadioTower,
  MonitorOff,
  Sun,
  Square,
  CircleDot,
} from "lucide-react";
import "./style.css";
type Data = {
  chat: { user: string; text: string; platform: string }[];
  state: Record<string, boolean | number>;
  stats: Record<string, any>;
  role: string;
  simulation: boolean;
  scenes: string[];
  direct: boolean;
  profiles: {
    id: string;
    width: number;
    height: number;
    kbps: number;
    fps: number;
    targets: string[];
  }[];
  delay: number;
  free: number;
};
const labels: Record<string, string> = {
  privacy: "Privat",
  safe: "Safe Mode",
  backup: "Ersatzbild",
  idle: "Bereit",
  program: "Programm",
  feeding: "Daten an FFmpeg",
  retry: "Neu verbinden",
  congested: "Rückstau",
  stopped: "Gestoppt",
  starting: "Verbindet",
};
function Logo() {
  return (
    <h2>
      <i>
        <CircleDot size={22} />
      </i>{" "}
      ueStreamHub
    </h2>
  );
}
function App() {
  const [key, setKey] = useState(""),
    [data, set] = useState<Data>(),
    [err, error] = useState(""),
    [img, image] = useState(""),
    [lite, light] = useState(false),
    [theme, choose] = useState(localStorage.theme || "Auto"),
    [stale, offline] = useState(false);
  const [page, navigate] = useState(0),
    [choice, pick] = useState(""),
    [still, frame] = useState(""),
    [last, taken] = useState(""),
    [time, clock] = useState(new Date());
  const scene = choice || data?.scenes[0] || "";
  const canPreview =
    data &&
    ["OWNER", "PRODUCER"].includes(data.role) &&
    !data.state.privacy &&
    !data.state.safe &&
    !stale &&
    !lite &&
    page === 0;
  const obsMode = data && !data.simulation && !data.direct;
  const request = async (path: string, body?: object) => {
    const r = await fetch("/api/" + path, {
      method: body ? "POST" : "GET",
      headers: {
        Authorization: "Bearer " + key,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(body),
      cache: "no-store",
      signal: AbortSignal.timeout(4500),
    });
    if (!r.ok) throw Error(String(r.status));
    return r;
  };
  useEffect(() => {
    if (!key) return;
    let active = true,
      timeout: number,
      url = "",
      count = 0;
    async function refresh() {
      try {
        const d: Data = await (await request("status")).json();
        if (!active) return;
        set(d);
        offline(false);
        if (!d.state.armed || d.state.privacy || lite) image("");
        else if (count++ % 2 === 0) {
          try {
            const blob = await (await request("preview/image")).blob();
            if (!active) return;
            URL.revokeObjectURL(url);
            url = URL.createObjectURL(blob);
            image(url);
          } catch {
            if (active) image("");
          }
        }
      } catch (e) {
        if (!active) return;
        offline(true);
        image("");
        if (String(e).includes("401")) {
          setKey("");
          error("Zugangsschlüssel ungültig.");
        }
      }
      if (active) timeout = window.setTimeout(refresh, 1000);
    }
    refresh();
    return () => {
      active = false;
      clearTimeout(timeout);
      URL.revokeObjectURL(url);
      image("");
    };
  }, [key, lite]);
  useEffect(() => {
    const t = setInterval(() => clock(new Date()), 1000);
    return () => clearInterval(t);
  }, []);
  useEffect(() => {
    if (
      !key ||
      !canPreview ||
      (obsMode ? !scene : !data?.state.armed || data?.state.outage)
    )
      return;
    let active = true,
      url = "",
      timer: number;
    async function read() {
      try {
        const blob = await (
          await (obsMode
            ? request("scene-preview", { name: scene })
            : request("preview/input"))
        ).blob();
        if (!active) return;
        URL.revokeObjectURL(url);
        url = URL.createObjectURL(blob);
        frame(url);
      } catch {
        if (active) frame("");
      }
      if (active) timer = window.setTimeout(read, 2100);
    }
    read();
    return () => {
      active = false;
      clearTimeout(timer);
      URL.revokeObjectURL(url);
      frame("");
    };
  }, [
    key,
    canPreview,
    scene,
    obsMode,
    data?.state.armed,
    data?.state.outage,
    data?.state.generation,
  ]);
  const night =
    theme === "Nacht" ||
    (theme === "Auto" &&
      (new Date().getHours() >= 21 || new Date().getHours() < 6));
  if (!data || !key)
    return (
      <main className="login">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            error("");
            setKey(String(new FormData(e.currentTarget).get("key")).trim());
          }}
        >
          <Logo />
          <h1>Regie öffnen</h1>
          <label>
            Zugangsschlüssel
            <input
              type="password"
              name="key"
              required
              autoComplete="current-password"
            />
          </label>
          <button className="primary">Verbinden</button>
          <p>{err || (stale && key ? "Server nicht erreichbar" : "")}</p>
        </form>
      </main>
    );
  const { state: s, stats: m, role: r, simulation: sim } = data;
  const admin = r === "OWNER",
    prod = admin || r === "PRODUCER",
    mod = prod || r === "MOD";
  const profiles = Object.keys(m).filter((k) => k.startsWith("profile-"));
  const command = async (action: string, name?: string) => {
    if (
      action === "start" &&
      !sim &&
      !confirm("Jetzt an alle eingerichteten Ziele senden?")
    )
      return;
    if (
      action === "release" &&
      !confirm("Privacy aufheben und Signal wieder zulassen?")
    )
      return;
    try {
      const state = await (
        await request("control/" + action, { generation: s.generation, name })
      ).json();
      set((old) => old && { ...old, state });
      if (action === "scene")
        taken(name + " · " + new Date().toLocaleTimeString("de-DE"));
      else if (action !== "lock" && action !== "unlock") {
        image("");
        frame("");
      }
      error("");
    } catch {
      error("Befehl nicht bestätigt. Serverstatus prüfen.");
    }
  };
  const blob = async (file: boolean) => {
    try {
      const u = URL.createObjectURL(
        await (await request(file ? "diagnostic" : "preview/audio")).blob(),
      );
      if (file) {
        const a = document.createElement("a");
        a.href = u;
        a.download = "diagnose.json";
        a.click();
      } else {
        await new Audio(u).play();
      }
      setTimeout(() => URL.revokeObjectURL(u), 5000);
    } catch {
      error("Abruf fehlgeschlagen.");
    }
  };
  const active = !!s.armed,
    blocked = !!s.privacy || !!s.safe;
  const source = sim
    ? "Testsignal"
    : data.direct
      ? "SRT direkt"
      : m.scene || "OBS getrennt";
  const first = m["profile-" + data.profiles[0].id];
  const canTake =
    prod && obsMode && !blocked && !s.locked && !stale && !!scene && !!m.scene;
  const panel = (i: number) => {
    navigate(i);
    window.scrollTo(0, 0);
  };
  const cta =
    admin &&
    (active ? (
      <button className="stop" onClick={() => command("stop")}>
        <Square size={15} />
        Stopp
      </button>
    ) : (
      <button
        className="primary"
        disabled={!!s.privacy || stale}
        onClick={() => command("start")}
      >
        <Radio />
        {sim ? "Test starten" : "Senden starten"}
      </button>
    ));
  const protection = mod && (
    <div className="flex protection">
      <button onClick={() => command("privacy")} disabled={!!s.privacy}>
        <EyeOff />
        Privacy
      </button>
      <button className="danger" onClick={() => command("dump")}>
        <Shield />
        Emergency Dump
      </button>
      {admin && !!s.privacy && (
        <button disabled={stale} onClick={() => command("release")}>
          Privacy freigeben
        </button>
      )}
    </div>
  );
  const profilesView = (
    <section>
      <h3>
        <Gauge />
        Ausgabeprofile
      </h3>
      {data.profiles.map((p) => {
        const out = m["profile-" + p.id];
        return (
          <article key={p.id}>
            <div className="line">
              <b>{p.id}</b>
              <span>{labels[out?.mode] || "Bereit"}</span>
            </div>
            <div className="line">
              <small>
                {p.width} × {p.height} · {p.fps} fps
              </small>
              <code>{out?.kbps ?? "—"} kbit/s</code>
            </div>
            <progress max={data.delay || 1} value={out?.buffer || 0} />
            <small>
              Puffer · {out?.buffer || 0} Segmente · {data.delay} s Soll
            </small>
          </article>
        );
      })}
    </section>
  );
  const network = (
    <section>
      <h3>
        <Wifi />
        SRT · Cloud → Server
      </h3>
      <div className="line">
        <small>Eingang</small>
        <code>
          {sim
            ? "Simulation"
            : m.camera_bps
              ? (m.camera_bps / 1e6).toFixed(2) + " Mbit/s"
              : "—"}
        </code>
      </div>
      {["received", "sent", "received_loss", "received_retrans"].map((k, i) => (
        <div className="line" key={k}>
          <small>
            {
              [
                "RX-Pakete",
                "TX-Pakete",
                "Verlustmeldungen",
                "Erneut empfangen",
              ][i]
            }
          </small>
          <code>
            {m.srt?.["srt_conns_packets_" + k]?.toLocaleString("de-DE") ?? "—"}
          </code>
        </div>
      ))}
      <div className="line">
        <small>Speicher frei</small>
        <code>{(data.free / 1024).toFixed(1)} GiB</code>
      </div>
    </section>
  );
  const targets = data.profiles.flatMap((p) => p.targets);
  const events = [
    stale && "Status veraltet",
    s.privacy && "Privacy gesperrt",
    s.safe && "Safe Mode aktiv",
    s.outage && "Testsignal unterbrochen",
    s.locked && "Szenen gesperrt",
    active && first?.mode === "backup" && "Ersatzbild auf Sendestrecke",
    !sim && !data.direct && !m.camera && "Kein stabiler Kameraeingang",
    !targets.length && "Kein Ziel eingerichtet",
    m.disk_error && "Aufnahmefehler",
    m.audit_error && "Protokollfehler",
    ...targets
      .filter((t) => ["retry", "congested"].includes(m[t]?.status))
      .map((t) => t + " · " + labels[m[t].status]),
  ].filter(Boolean);
  const outputs = (
    <section>
      <h3>
        <RadioTower />
        Ausgabeziele
      </h3>
      {!targets.length && <p>Keine Ziele konfiguriert</p>}
      {targets.map((t) => {
        const w = m[t];
        return (
          <article key={t}>
            <div className="line">
              <b>{t}</b>
              <span className={w?.status === "feeding" ? "ok" : ""}>
                {labels[w?.status] || "Bereit"}
              </span>
            </div>
            <div className="line">
              <small>
                {data.profiles.find((p) => p.targets.includes(t))?.id}
              </small>
              <code>{w?.bytes ? (w.bytes / 1e6).toFixed(1) + " MB" : "—"}</code>
            </div>
            {!!w?.reconnects && <small>Neustarts · {w.reconnects}</small>}
          </article>
        );
      })}
      <small>
        {sim
          ? "Lokale Testdateien"
          : "Übergabe an FFmpeg · kein bestätigter Plattformstatus"}
      </small>
    </section>
  );
  const alerts = (
    <section>
      <h3>
        <Bell />
        Meldungen
      </h3>
      {events.length ? (
        events.map((e) => (
          <article key={String(e)} className="notice">
            {String(e)}
          </article>
        ))
      ) : (
        <small>Keine aktiven Warnungen</small>
      )}
    </section>
  );
  const display = (pre: boolean) => {
    const url = pre ? still : img;
    const caption = pre
      ? obsMode
        ? scene
        : source
      : labels[first?.mode] || "Bereit";
    return (
      <section className={"screen " + (pre ? "preview" : "program")}>
        <div className="line">
          <h4>
            <em />
            {pre ? "Vorschau" : "Programm"}
          </h4>
          <small>{caption}</small>
        </div>
        <div className="monitor">
          {!lite &&
          !stale &&
          !s.privacy &&
          url &&
          (pre ? canPreview : active) ? (
            <img src={url} alt={pre ? "Vorschau" : "Programm"} />
          ) : (
            <>
              <MonitorOff size={28} />
              <span>
                {stale
                  ? "Verbindung verloren"
                  : s.privacy
                    ? "Privacy aktiv"
                    : lite
                      ? "Bild aus"
                      : pre && !prod
                        ? "Zugriff eingeschränkt"
                        : !active && (!pre || !obsMode)
                          ? "Standby"
                          : pre && s.outage
                            ? "Signal fehlt"
                            : "Kein Bild"}
              </span>
            </>
          )}
        </div>
        <div className="line">
          <small>
            {pre
              ? obsMode
                ? "OBS-Szene"
                : "Vor Verzögerung"
              : "Profil 1 · Stichprobe"}
          </small>
          {pre ? (
            <button onClick={() => light(!lite)}>
              {lite ? "Bilder an" : "Bilder aus"}
            </button>
          ) : (
            mod && (
              <button
                disabled={!active || blocked || stale}
                onClick={() => blob(false)}
              >
                <Volume2 />
                Tonprobe
              </button>
            )
          )}
        </div>
      </section>
    );
  };
  return (
    <div className={night ? "night shell" : "shell"}>
      <nav>
        <i>
          <CircleDot size={22} />
        </i>
        {[MonitorPlay, CircleCheck, MessageSquare, Settings].map((Icon, i) => (
          <button
            key={i}
            aria-current={page === i ? "page" : undefined}
            onClick={() => panel(i)}
          >
            <span>
              <Icon size={22} />
            </span>
            {["Regie", "Status", "Chat", "Einstellungen"][i]}
          </button>
        ))}
        <button
          aria-label="Nachtmodus wechseln"
          className="theme"
          onClick={() => {
            localStorage.theme = night ? "Dunkel" : "Nacht";
            choose(localStorage.theme);
          }}
        >
          {night ? <Sun /> : <Moon />}
        </button>
      </nav>
      <main>
        <header>
          <h2>ueStreamHub</h2>
          <small>
            {["Regie", "Status", "Multi-Chat", "Einstellungen"][page]}
          </small>
          {sim && <b className="amber">Simulation</b>}
          <span className="chip">
            <Video />
            {source}
          </span>
          <span className={stale ? "stop chip" : "online chip"}>
            <Server />
            {stale ? "Getrennt" : "Server"}
          </span>
          <code>{time.toLocaleTimeString("de-DE")}</code>
          {cta}
        </header>
        {(err || stale) && (
          <p role="alert">
            {stale ? "Verbindung verloren · Befehle nicht bestätigt" : err}
          </p>
        )}
        {page !== 0 && protection}
        {page === 0 && (
          <div className="desk">
            <div className="board">
              <div className="switcher">
                {display(true)}
                <div className="bridge">
                  {obsMode ? (
                    <button
                      className="take"
                      disabled={!canTake}
                      onClick={() => command("scene", scene)}
                    >
                      <Play fill="currentColor" />
                      TAKE
                    </button>
                  ) : (
                    <div className="delay">
                      <Timer />
                      <b>{data.delay} s</b>
                      <small>Verzögerung</small>
                    </div>
                  )}
                  {prod && obsMode && (
                    <button
                      disabled={stale}
                      onClick={() => command(s.locked ? "unlock" : "lock")}
                    >
                      <Lock />
                      {s.locked ? "Freigeben" : "Sperren"}
                    </button>
                  )}
                  {last && <small>{last}</small>}
                </div>
                {display(false)}
              </div>
              {obsMode && prod && (
                <div className="flex scenes">
                  {data.scenes.map((n) => (
                    <button
                      key={n}
                      aria-pressed={scene === n}
                      onClick={() => {
                        if (scene !== n) {
                          frame("");
                          pick(n);
                        }
                      }}
                    >
                      {scene === n && <CircleCheck />}
                      {n}
                    </button>
                  ))}
                </div>
              )}
              <div className="tools">
                {protection}
                <div className="flex">
                  {prod && (
                    <button
                      disabled={stale}
                      aria-pressed={!!s.safe}
                      onClick={() => command(s.safe ? "normal" : "safe")}
                    >
                      {s.safe ? "Normalbetrieb" : "Safe Mode"}
                    </button>
                  )}
                  {sim && prod && (
                    <button
                      disabled={stale}
                      onClick={() => command(s.outage ? "restore" : "outage")}
                    >
                      <Activity />
                      {s.outage
                        ? "Signal wiederherstellen"
                        : "Ausfall simulieren"}
                    </button>
                  )}
                </div>
              </div>
              <div className="pair">
                {profilesView}
                {network}
              </div>
            </div>
            <aside>
              {outputs}
              {alerts}
            </aside>
          </div>
        )}
        {page === 1 && (
          <div className="pair">
            {network}
            {profilesView}
            {outputs}
            {alerts}
          </div>
        )}
        {page === 2 && (
          <section>
            <h3>
              <MessageSquare />
              Multi-Chat
            </h3>
            <small>
              Twitch · {m.twitch_chat || "Inaktiv"} &nbsp; YouTube ·{" "}
              {m.youtube_chat || "Inaktiv"}
            </small>
            {!data.chat.length && (
              <p>
                {sim
                  ? "Im Testmodus sind Chatdienste deaktiviert."
                  : "Keine Nachrichten"}
              </p>
            )}
            {[...data.chat].reverse().map((c, i) => (
              <article key={i}>
                <small>{c.platform}</small> <b>{c.user}</b> {c.text}
              </article>
            ))}
          </section>
        )}
        {page === 3 && (
          <section className="settings">
            <h3>
              <Settings />
              Einstellungen
            </h3>
            <div className="line">
              Farbschema
              <select
                aria-label="Farbschema"
                value={theme}
                onChange={(e) => {
                  localStorage.theme = e.target.value;
                  choose(e.target.value);
                }}
              >
                {["Auto", "Dunkel", "Nacht"].map((t) => (
                  <option key={t}>{t}</option>
                ))}
              </select>
            </div>
            <label className="line">
              Vorschaubilder deaktivieren
              <input
                type="checkbox"
                checked={lite}
                onChange={(e) => light(e.target.checked)}
              />
            </label>
            <div className="line">
              Angemeldet als <b>{r}</b>
            </div>
            <div className="flex">
              {admin && (
                <button onClick={() => blob(true)}>
                  <Download />
                  Diagnose exportieren
                </button>
              )}
              <button
                onClick={() => {
                  setKey("");
                  set(undefined);
                  pick("");
                  taken("");
                  navigate(0);
                }}
              >
                <LogOut />
                Abmelden
              </button>
            </div>
          </section>
        )}
      </main>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js");
