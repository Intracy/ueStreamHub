import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";
type Data = {
  chat: { user: string; text: string; platform: string }[];
  state: Record<string, boolean | number>;
  stats: Record<string, any>;
  role: string;
  simulation: boolean;
  scenes: string[];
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
      <i>▮▏▮</i> ueStreamHub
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
  const button = (a: string, t: string, cls = "") => (
    <button
      className={cls}
      disabled={stale && !["privacy", "dump", "stop"].includes(a)}
      onClick={() => command(a)}
    >
      {t}
    </button>
  );
  return (
    <div className={night ? "night" : ""}>
      <main>
        <header>
          <Logo />
          <aside>
            {sim ? "Simulation" : "Sendebetrieb"} · {r}
          </aside>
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
          <button
            onClick={() => {
              setKey("");
              set(undefined);
            }}
          >
            Abmelden
          </button>
        </header>
        <div className="title">
          <h1>Regie</h1>
          <strong>
            {stale
              ? "Verbindung verloren"
              : s.privacy
                ? "Privacy gesperrt"
                : s.armed
                  ? s.safe
                    ? "Safe Mode"
                    : "Ausgabe läuft · lokal"
                  : "Standby"}
          </strong>
          {admin &&
            (s.armed
              ? button("stop", "Stopp", "red")
              : !s.privacy &&
                button(
                  "start",
                  sim ? "Test starten" : "Senden starten",
                  "primary",
                ))}
        </div>
        {(err || stale) && (
          <p role="alert">
            {stale ? "Keine aktuellen Daten · Steuerung nicht bestätigt" : err}
          </p>
        )}
        <div className="grid">
          <section>
            <div className="row">
              <h3>Programmausgang</h3>
              <button onClick={() => light(!lite)}>
                {lite ? "Vorschau an" : "Daten sparen"}
              </button>
            </div>
            {!lite && (
              <div className="monitor">
                {img && !s.privacy && s.armed && !stale ? (
                  <img src={img} alt="Letzte Programm-Stichprobe" />
                ) : (
                  <span>
                    {s.privacy
                      ? "Privacy aktiv"
                      : s.armed
                        ? "Warte auf Bild"
                        : "Keine Ausgabe"}
                  </span>
                )}
              </div>
            )}
            <div className="row">
              <small>Vorschau alle 2 s · Profil 1</small>
              {mod && !!s.armed && !s.privacy && (
                <button onClick={() => blob(false)}>Tonprobe · 1 s</button>
              )}
            </div>
          </section>
          <section>
            <h3>Steuerung</h3>
            {mod && (
              <div className="controls">
                {button("privacy", "Privacy")}
                {button("dump", "Emergency Dump", "red")}
                {admin && !!s.privacy && button("release", "Privacy freigeben")}
                {prod && (
                  <>
                    {button(
                      s.locked ? "unlock" : "lock",
                      s.locked ? "Sperre lösen" : "Szenen sperren",
                    )}
                    {button(
                      s.safe ? "normal" : "safe",
                      s.safe ? "Normalbetrieb" : "Safe Mode",
                    )}
                  </>
                )}
              </div>
            )}
            {sim ? (
              <>
                <h4>Verbindungstest</h4>
                {prod &&
                  button(
                    s.outage ? "restore" : "outage",
                    s.outage ? "Signal wiederherstellen" : "Ausfall simulieren",
                  )}
                <p>
                  Lokales Testbild und Testton. Keine Übertragung an
                  Plattformen.
                </p>
              </>
            ) : (
              <>
                <h4>OBS · {m.scene || "Nicht verbunden"}</h4>
                {prod &&
                  data.scenes.map((n) => (
                    <button
                      key={n}
                      disabled={!!(s.locked || s.privacy || s.safe || stale)}
                      onClick={() => command("scene", n)}
                    >
                      {n}
                    </button>
                  ))}
              </>
            )}
            <h4>Speicher frei</h4>
            <b>{(data.free / 1024).toFixed(1)} GiB</b>
          </section>
        </div>
        <div className="grid">
          <section>
            <h3>Ausgabeprofile · {data.delay} s Soll-Verzögerung</h3>
            {profiles.map((k) => {
              const p = m[k];
              return (
                <article key={k}>
                  <div className="row">
                    <b>{k.slice(8)}</b>
                    <strong>{labels[p.mode]}</strong>
                  </div>
                  <progress max={data.delay || 1} value={p.buffer || 0} />
                  <small>
                    {p.kbps ?? 0} kbit/s TS · {p.buffer ?? 0} Segmente ·{" "}
                    {p.targets ?? 0} Ziele
                  </small>
                </article>
              );
            })}
            {Object.keys(m)
              .filter((k) => m[k]?.status)
              .map((k) => (
                <div key={k} className="row">
                  <b>{k}</b>
                  <small>
                    {labels[m[k].status]} · {m[k].reconnects ?? 0} Neustarts
                  </small>
                </div>
              ))}
          </section>
          <section>
            <h3>SRT · Cloud → Server</h3>
            <div className="row">
              <small>Kamera · Transport</small>
              <b>
                {sim
                  ? "Testmodus"
                  : m.camera_bps
                    ? (m.camera_bps / 1e6).toFixed(2) + " Mbit/s"
                    : "Kein Messwert"}
              </b>
            </div>
            {!sim && !m.camera && <p>Warte auf stabilen Kameraeingang.</p>}
            {["received", "sent", "received_loss", "received_retrans"].map(
              (k, i) => (
                <div key={k} className="row">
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
                  <b>
                    {m.srt?.["srt_conns_packets_" + k]?.toLocaleString(
                      "de-DE",
                    ) ?? "—"}
                  </b>
                </div>
              ),
            )}
            {admin && (
              <button onClick={() => blob(true)}>Diagnose exportieren</button>
            )}
          </section>
        </div>
        {!sim && (
          <section>
            <h3>Multi-Chat</h3>
            <small>
              Twitch · {m.twitch_chat || "Inaktiv"} &nbsp; YouTube ·{" "}
              {m.youtube_chat || "Inaktiv"}
            </small>
            <div style={{ maxHeight: 320, overflow: "auto" }}>
              {[...data.chat].reverse().map((c, i) => (
                <div key={i} style={{ overflowWrap: "anywhere" }}>
                  <small>{c.platform}</small> <strong>{c.user}</strong> {c.text}
                </div>
              ))}
            </div>
          </section>
        )}
      </main>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js");
