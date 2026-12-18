# ueStreamHub

Self-hosted IRL-Regie für einen Kameraeingang. **Entwicklungsstand 0.1.0, Laborbetrieb.**
Der Server startet immer im Standby. Die Beispielkonfiguration erzeugt zwei lokale Testausgaben.
Für einen echten Stream sind separate Anwendungen und eigene Zugangsdaten erforderlich.

## Regie

![Regie im lokalen Testbetrieb](docs/regie.jpg)

Die Bedienung orientiert sich an [ueBroadcast](https://github.com/Intracy/ueBroadcast).
Im OBS-Betrieb wählen Owner und Producer eine Szene für die grüne Vorschau.
Erst **TAKE** schaltet die Szene in OBS auf Programm. Der rote Monitor zeigt
Stichproben des lokalen, verzögerten Ausgangs von Profil 1. Der Szenenname im
Kopf bezieht sich auf OBS und kann dem Ausgang daher voraus sein.
In Simulation und direktem SRT-Betrieb zeigt die grüne Vorschau den Eingang
vor der Verzögerung. Die Mitte zeigt dann die eingestellte Pufferzeit.
Bilder aktualisieren sich ungefähr alle zwei Sekunden. Bei ausgeschalteten Bildern
bleibt TAKE verfügbar. Auf dem Smartphone liegt die Navigation am unteren Rand.

## In fünf Minuten zum lokalen Test (nach Installation der Werkzeuge)

Benötigt werden Rust 1.90 oder neuer, Node 22.12+ mit npm und FFmpeg mit ffprobe,
libx264, AAC, lavfi, RTSP und libsrt im PATH. Für die Tests zusätzlich Python 3.11+.
Vom Projektstamm im macOS-Terminal oder unter Linux:

```sh
cp -n config.example.json config.json
(cd web && npm ci && npm run build)
cargo build --locked
cargo run --locked -- benchmark
export HUB_OWNER="$(openssl rand -hex 32)"
printf '%s\n' "$HUB_OWNER"
cargo run --locked
```

[Regie öffnen](http://127.0.0.1:8787). Den gerade lokal erzeugten Schlüssel eingeben.
**Test starten**, die Soll-Verzögerung plus einige Sekunden abwarten, Tonprobe hören,
Ausfall simulieren und wiederherstellen. Mit Emergency Dump die Ausgabe sperren.
Bei Privacy bleibt die Sperre auch nach Stopp und Neustart erhalten. Zum Zurückschalten
als Owner freigeben. Vor dem Schließen Stopp drücken. Das Terminal mit Strg+C beenden.

Die Testausgaben unter runtime/test-*.ts wachsen bis zum Stopp oder zur Speicherreserve.
Aufnahmen nach Sichtprüfung selbst entfernen. runtime enthält private Dateien.
Zum Starten ohne Kompilierung später aus demselben Verzeichnis target/debug/uestreamhub
aufrufen. Für einen optimierten Build cargo build --release --locked verwenden.

Windows PowerShell (mit Rust MSVC, C++ Build Tools, Node und FFmpeg, noch ungetestet):

```powershell
if (!(Test-Path config.json)) { Copy-Item config.example.json config.json }
Push-Location web
npm ci
npm run build
Pop-Location
$env:HUB_OWNER = [guid]::NewGuid().ToString("N")
$env:HUB_OWNER
cargo run --locked
```

## Betriebswege

1. **Simulation** ist voreingestellt. Generiertes Testbild mit 440-Hz-Ton. Lokale Dateien,
   keine OBS-, Chat- oder Plattformverbindung. Das simulierte Funkloch stoppt die Quelle.
2. **Direkter SRT-Test** mit simulation=false, direct_srt=true, genau einem Profil
   und record_clean=false. HUB_SRT_URL als FFmpeg-Listener setzen, beispielsweise
   srt://127.0.0.1:19711?mode=listener für einen lokalen Sender. Bei externen Tests
   abgesicherten UDP-Zugang und SRT-Verschlüsselung verwenden. OBS wird umgangen.
3. **Regie mit OBS** mit simulation=false und direct_srt=false. Siehe unten.

In den beiden Sendemodi die vollständigen Ziel-URLs in den in profiles[].targets benannten
Umgebungsvariablen bereitstellen. Beispiele sind TWITCH_URL und YOUTUBE_URL.
Verwendet werden rtmps://, rtmp:// oder srt://. Nur eingerichtete Ziele werden gestartet.
Für einen Labortest statt einer Plattform dieses lokale Ziel verwenden:

```sh
# Separates Terminal, vor dem Klick auf Start
ffmpeg -i 'srt://127.0.0.1:19712?mode=listener' -c copy empfang.ts
# Im Serverterminal vor dem Serverstart
export TWITCH_URL='srt://127.0.0.1:19712?mode=caller&pkt_size=1316'
```

**Alle gültig konfigurierten Ziele senden beim Start.** Für lokale Versuche alle anderen
Zielvariablen entfernen. Die Bezeichnung im Dashboard ist der Variablenname.
Der Worker-Status beschreibt die lokale Datenübergabe und bestätigt keinen öffentlichen Livestatus.

## LiveU und OBS einrichten

- MediaMTX 1.x separat installieren. mediamtx.example.yml mit der installierten Version
  abgleichen und die Platzhalter-Passphrase vor dem Start durch ein langes zufälliges
  Geheimnis ersetzen. Eigene YAML außerhalb des Projekts aufbewahren. Nur den benötigten
  SRT-UDP-Port für den Sender freigeben. Andere Dienste bleiben lokal.
- LiveU Solo PRO über LRT mit SRT Caller auf den erreichbaren Listener, UDP 8890,
  Stream-ID publish:camera und passender Passphrase konfigurieren. Konkrete Portal-,
  NAT- und Firmwarekompatibilität vor Ort prüfen. H.264/AAC als erster Test.
- In OBS eine Medienquelle rtsp://127.0.0.1:8554/camera hinzufügen. Browser-Alerts
  und Szenen in OBS erstellen. Szenennamen in config.json angleichen.
- OBS-WebSocket mit Passwort auf Port 4455 lokal absichern. OBS_PASSWORD setzen.
  Als benutzerdefinierten OBS-Streamingserver rtmp://127.0.0.1:1935 und Stream-Key
  program setzen. In OBS Streaming starten. Kein paralleles Senden aus OBS an die Plattformen.
- Auf dem Mac die Encoder in config.json auf h264_videotoolbox umstellen und die
  gewünschte Profilauflösung, fps und kbps setzen. Der Benchmark testet zehn Sekunden
  synthetisches Material pro Profil parallel. Ausfall führt zu einem Fehlercode.
  Keine automatische Profilauswahl. Die kleinen CPU-Beispielprofile sind für den Test gedacht.
- Prüfen, ob MediaMTX unter 127.0.0.1:9998/metrics einen steigenden
  paths_inbound_bytes-Zähler für camera liefert. Ohne passende Metrik bleibt die
  automatische Umschaltung auf Ersatz. Bei manuell gesperrter Szene bleibt das
  OBS-Programm zugelassen. Bei Ausfall des Programms greift unabhängig davon das Ersatzbild.

## Medien und Steuerung

- backup ist ein lokaler Dateipfad mit Bild und Ton. Vor Start werden die ersten
  30 Sekunden für jedes Profil vorbereitet, kurze Dateien werden wiederholt.
  Leer bedeutet dunkles, stummes Ersatzbild. Safe Mode und Privacy verwenden immer das stille Bild.
- delay ist die Mindestwartezeit pro fertigem Segment in Sekunden, 0 bis 300. Weitere
  Verzögerung entsteht durch Encoder, Segmentierung und Player. Pro Profil sind 256 MiB
  reservierbarer Puffer vorgesehen. Bei Überlauf werden alte Segmente entfernt.
- record_clean speichert die Kamera via MediaMTX ohne Transcoding, record_program
  die verzögerte Ausgabe pro Profil. Segmentierung ungefähr alle fünf Minuten. reserve_mb
  schützt vor weiterer Belegung. Keine automatische Löschung. Bereits erstellte Dateien
  werden durch Privacy nicht rückwirkend entfernt.
- Optionale Umgebungsvariablen HUB_PRODUCER, HUB_MOD und HUB_VIEWER erhalten eigene
  zufällige Schlüssel mit mindestens 24 Zeichen. Viewer sieht die Ausgabevorschau.
  Mod kann Privacy sperren und den Puffer verwerfen. Producer steuert zusätzlich Szenen,
  Sperre, Ausfallsimulation und Safe Mode. Owner darf starten, stoppen, freigeben
  und die JSON-Diagnose exportieren. Die SQLite-Historie protokolliert Rolle und Aktion.
- Lesender Chat nur außerhalb der Simulation. Twitch über TWITCH_CHANNEL, TWITCH_NICK
  und TWITCH_CHAT_TOKEN ohne oauth:-Präfix. YouTube über YT_CHAT_ID und YT_CHAT_TOKEN
  mit gültigem Nutzerzugriff. Bis 80 Meldungen im RAM. Keine Einblendung im Sendebild.
  Tokenbeschaffung und Erneuerung erfolgen extern.
- Für externe Steuerung einen authentifizierten HTTPS-Reverse-Proxy über ein privates
  VPN vor 127.0.0.1:8787 einrichten. Zugriff auf alle Pfade einschließlich /api absichern.
  Auf dem Smartphone die HTTPS-Seite zum Startbildschirm hinzufügen. Der Service Worker
  speichert weder Medien noch Steuerbefehle offline.

## Überprüfung

Tests nacheinander bei gestopptem Server ausführen. Lokale Ports 8787 und 19711–19715 freihalten.

```sh
cargo test --locked
cargo build --locked
python3 tests/smoke.py
python3 tests/srt.py
# Optional mit Python-Paket websockets >= 13
python3 tests/obs_preview.py
```

Details zu Architektur, Lücken und Abnahme in [STATUS.md](STATUS.md).
