# ueStreamHub einrichten

[Zurück zur Installation](../README.md#installation) · [Grenzen der Alpha](../STATUS.md)

Beginne mit der Simulation und stoppe den Server vor Konfigurationsänderungen. Die Anwendung liest `config.json` und die Umgebungsvariablen beim Start. Alle Terminalbeispiele verwenden eine macOS- oder Linux-Shell im Projektverzeichnis.

| Betriebsart | `simulation` | `direct_srt` | Quelle |
| --- | --- | --- | --- |
| Lokaler Test | `true` | `false` | Generiertes Testbild und Ton |
| SRT direkt | `false` | `true` | Ein SRT-Sender, genau ein Profil |
| Regie mit OBS | `false` | `false` | OBS-Programm über MediaMTX |

Fehlt `direct_srt` in der [Beispieldatei](../config.example.json), gilt `false`.

> [!WARNING]
> Im Sendebetrieb startet ein Klick alle konfigurierten Ziele. Prüfe vorab die Liste **Ausgabeziele**. Nutze zum Testen nur lokale Adressen. Bewahre Konfigurationen, Zugangsdaten und Aufzeichnungen außerhalb öffentlicher Verzeichnisse auf. Ziel-URLs können in der lokalen Prozessliste sichtbar sein.

## Direkter SRT-Test

Für den kürzesten automatisierten Test genügt [tests/srt.py](../tests/srt.py). Für den manuellen Test brauchst du drei Terminals und einen FFmpeg-Build mit SRT. Kontrolliere die Unterstützung mit `ffmpeg -hide_banner -protocols | grep -w srt`.

**1. Empfänger starten.** Dieser Befehl wartet lokal auf die Ausgabe und schreibt eine Datei. Wähle einen freien Dateinamen.

```sh
ffmpeg -i 'srt://127.0.0.1:19712?mode=listener' -c copy empfang.ts
```

**2. Regie vorbereiten.** Setze in deiner lokalen `config.json` die Werte `"simulation": false`, `"direct_srt": true` und `"record_clean": false`. Behalte in `profiles` nur das erste Profil und darin nur `"targets": ["TWITCH_URL"]`. Der Name bezeichnet eine Variable. Ihr Wert zeigt hier auf den lokalen Empfänger.

```sh
export HUB_SRT_URL='srt://127.0.0.1:19711?mode=listener'
export TWITCH_URL='srt://127.0.0.1:19712?mode=caller&pkt_size=1316'
export HUB_OWNER="$(openssl rand -hex 32)"
printf '%s\n' "$HUB_OWNER"
cargo run --locked
```

Öffne die [Regie](http://127.0.0.1:8787), melde dich an und wähle **Senden starten**. Damit öffnet der Eingangsprozess den SRT-Listener. Bis zum ersten Signal läuft das Ersatzbild.

**3. Testsignal senden.** Starte im dritten Terminal einen Sender.

```sh
ffmpeg -re -f lavfi -i testsrc2=s=640x360:r=30 \
  -f lavfi -i sine=frequency=700:sample_rate=48000 \
  -c:v libx264 -preset ultrafast -g 30 -c:a aac -t 25 \
  -f mpegts 'srt://127.0.0.1:19711?mode=caller&pkt_size=1316'
```

Nach dem Füllen des Puffers erscheint das Testbild im Programm. Nach 25 Sekunden endet die Quelle. Beobachte den Wechsel auf das Ersatzbild und drücke **Stopp**. Beende die Prozesse, prüfe die Datei mit `ffprobe empfang.ts` und entferne die Testvariablen mit `unset HUB_SRT_URL TWITCH_URL`. Für den nächsten lokalen Test setze `simulation` wieder auf `true` und `direct_srt` auf `false`.

## LiveU und OBS

Dieser Aufbau ist für einen LiveU Solo PRO mit LRT vorgesehen und muss mit der eigenen Hardware geprüft werden.

| Station | Einstellung | Prüfschritt |
| --- | --- | --- |
| [MediaMTX](https://mediamtx.org/) | [Beispiel für 1.x](../mediamtx.example.yml) mit der eigenen Version abgleichen. Eine Kopie außerhalb des Repos anlegen, die Platzhalter-Passphrase ersetzen und MediaMTX damit starten. | Die Metriken unter `http://127.0.0.1:9998/metrics` sind lokal erreichbar. |
| LiveU Solo PRO | In der [LiveU-Cloud](https://solohelp.liveu.tv/hc/en-us/articles/13933926074395-How-Can-I-Setup-An-SRT-Destination) SRT Caller mit erreichbarer Zieladresse, UDP 8890, Stream-ID `publish:camera` und passender Passphrase einrichten. Für den ersten Test H.264/AAC verwenden. | Der Zähler `paths_inbound_bytes` für `camera` steigt. Firewall, NAT und Portal-Einstellungen prüfen, falls kein Signal ankommt. |
| [OBS Studio](https://obsproject.com/) | Medienquelle `rtsp://127.0.0.1:8554/camera` hinzufügen. Szenen und Browser-Alerts einrichten. Szenennamen in `config.json` unter `scenes` übernehmen. | Das Kamerabild ist in OBS sichtbar. |
| OBS-Ausgang | Benutzerdefinierter Server `rtmp://127.0.0.1:1935`, Stream-Key `program`. In OBS den Stream zum lokalen Server starten. | Unter `rtsp://127.0.0.1:8554/program` liegt Bild mit Ton an. |
| OBS-Steuerung | WebSocket lokal auf Port 4455 mit Passwort betreiben. Vor dem Serverstart `OBS_PASSWORD` in der Umgebung setzen. | Die Regie zeigt den aktuellen Szenennamen. Eine andere Szene wählen und mit **TAKE** übernehmen. |
| ueStreamHub | Beide Modusschalter auf `false` setzen. Zunächst nur ein lokales Ziel wie oben konfigurieren. | Die grüne Vorschau zeigt die gewählte OBS-Szene. Die rote Programmansicht folgt zeitversetzt. |

Nur den benötigten SRT-UDP-Port für den externen Sender zugänglich machen. Die Metriken und OBS-Steuerung bleiben im geschützten Netz. Der Mac misst die SRT-Verbindung ab der LiveU-Cloud. Die Werte sagen nichts über die einzelnen SIM-Karten aus.

**Wenn das Ersatzbild bleibt:** Prüfe den Kamerazähler und den OBS-Ausgang getrennt. Nach drei Abfragen ohne Zuwachs sperrt die Automatik den Kameraeingang. Nach drei steigenden Messungen gibt sie ihn wieder frei. Eine manuell gesperrte Szene kann das OBS-Programm auch ohne Kamerametrik zulassen.

## Profile und Medien

Für jedes Profil legst du Breite, Höhe, Bildrate, Videobitrate in kbit/s, Encoder und Ziele fest. Die Alpha beschneidet das Bild mittig auf das Zielformat. Überprüfe vor allem die Position von Text und Alerts im Hochformat.

```json
{
  "name": "wide",
  "width": 1920,
  "height": 1080,
  "fps": 60,
  "kbps": 6000,
  "encoder": "h264_videotoolbox",
  "targets": ["TWITCH_URL"]
}
```

Das Beispiel ersetzt ein Objekt in `profiles`. Teste es auf dem Mac zuerst mit `simulation: true` und `cargo run --locked -- benchmark`. Der Benchmark codiert zehn Sekunden Testmaterial je Profil parallel. Er wählt keine Einstellungen automatisch aus. Bei Problemen nutze für den ersten Test die kleinen `libx264`-Profile aus der Beispieldatei.

| Option | Wirkung |
| --- | --- |
| `targets` | Eindeutige Variablennamen mit Endung `_URL`. Hinterlege vollständige Zieladressen mit `rtmps://`, `rtmp://` oder `srt://` in der Umgebung. Mehrere Ziele desselben Profils teilen den Videostream. |
| `delay` | 0 bis 300 Sekunden Mindestwartezeit pro fertigem Segment. Die Speicherschlange ist auf 256 MiB je Profil begrenzt. Bei Überlauf entfallen ältere Segmente. Weitere Latenz entsteht durch Segmentierung, Encoder und Player. |
| `backup` | Pfad zu einem lokalen Video mit Ton. Der Server bereitet je Profil die ersten 30 Sekunden vor und wiederholt kurze Videos. Ein leerer Pfad ergibt ein dunkles, stummes Bild. Safe Mode und Privacy verwenden immer das stille Bild. |
| `record_clean` | Speichert das originale Kamerasignal von MediaMTX ohne erneutes Encoding. |
| `record_program` | Speichert das verzögerte Programm je Profil. Die Aufnahme wird ungefähr alle fünf Minuten aufgeteilt. |
| `reserve_mb` | Freier Speicher, der als Reserve erhalten bleiben soll. Es gibt keine automatische Löschung. Privacy entfernt bereits gespeicherte Dateien nicht. |

**Daten an FFmpeg** bestätigt die lokale Übergabe. Kontrolliere auf der jeweiligen Plattform separat, ob die Übertragung für Zuschauer sichtbar ist.

## Zugriff und Chat

Lege für jede benötigte Rolle einen eigenen zufälligen Schlüssel mit mindestens 24 Zeichen als Umgebungsvariable an. Pro Rolle gibt es derzeit einen gemeinsamen Schlüssel. Die lokale SQLite-Historie protokolliert Rolle und Aktion.

| Rolle | Zusätzliche Rechte gegenüber der Zeile darüber |
| --- | --- |
| `HUB_VIEWER` | Status, Chat und Programmansicht lesen |
| `HUB_MOD` | Tonprobe abrufen, Privacy und Emergency Dump auslösen |
| `HUB_PRODUCER` | Eingangsvorschau sehen, Szenen wechseln und sperren, Safe Mode und Ausfallsimulation steuern |
| `HUB_OWNER` | Starten, stoppen, Privacy freigeben und JSON-Diagnose exportieren |

**Smartphone.** Leite eine private HTTPS-Adresse über einen authentifizierten Reverse-Proxy an `127.0.0.1:8787` weiter. Beschränke den Zugriff einschließlich `/api` auf dein VPN. Öffne diese Adresse auf dem Smartphone und füge sie zum Startbildschirm hinzu. Ohne Verbindung zum Server lassen sich keine Befehle bestätigen.

**Chat.** Die Regie liest außerhalb der Simulation bis zu 80 Meldungen in den Arbeitsspeicher. Sie blendet sie nicht im Sendebild ein. Beschaffe und erneuere die Tokens separat.

- Twitch benötigt `TWITCH_CHANNEL`, `TWITCH_NICK` und `TWITCH_CHAT_TOKEN` ohne das Präfix `oauth:`.
- YouTube benötigt `YT_CHAT_ID` und `YT_CHAT_TOKEN` mit gültigem Nutzerzugriff.

## Tests

Stoppe zunächst den Server und halte die lokalen Ports 8787 und 19711–19715 frei. Verwende Python 3.11+ für die Integrationstests. Führe sie **nacheinander** aus.

```sh
cargo test --locked
cargo build --locked
python3 tests/smoke.py
python3 tests/srt.py
# Optional mit installiertem Python-Paket websockets >= 13
python3 tests/obs_preview.py
```

Der Smoke-Test prüft beide Ausgabeformate und das Failover. Der SRT-Test kombiniert einen lokalen Empfänger mit einem absichtlich gestörten RTMP-Ziel. Der OBS-Test simuliert die WebSocket-Schnittstelle. Für einen optimierten Build verwende `cargo build --release --locked` und starte anschließend `./target/release/uestreamhub` aus dem Projektverzeichnis.

[Zurück zur README](../README.md) · [Abnahmeprotokoll](../STATUS.md)
