<p align="center">
  <img src="docs/hero.jpg" width="100%" alt="ueStreamHub – Deine IRL-Regie im Browser">
</p>

<p align="center">
  <a href="#installation"><strong>Installation</strong></a> &nbsp;·&nbsp;
  <a href="#funktionen">Funktionen</a> &nbsp;·&nbsp;
  <a href="#screenshots">Screenshots</a> &nbsp;·&nbsp;
  <a href="docs/BETRIEB.md">LiveU &amp; OBS einrichten</a> &nbsp;·&nbsp;
  <a href="STATUS.md">Entwicklungsstand</a>
</p>

**ueStreamHub** ist eine selbst gehostete Regie für IRL-Streams. Du schickst ein Kamerasignal an deinen Server und verteilst es von dort im Quer- und Hochformat an mehrere Ziele. Im Browser siehst du, was gerade ankommt und was den Server nach der eingestellten Verzögerung verlässt.

Reißt die Verbindung unterwegs ab, kann ueStreamHub ein lokales Ersatzvideo abspielen. Sobald wieder ein verwertbares Signal vorliegt, kehrt die Regie automatisch zum Programm zurück. Du kannst den gesamten Ablauf mit einem Testbild ausprobieren, bevor du eine Kamera anschließt.

> [!NOTE]
> **Version 0.1.0 · Alpha** — Die Beispielkonfiguration schreibt ausschließlich lokale Testdateien. Der Testbetrieb unter Linux ist geprüft. Die Abnahme auf Apple Silicon, unter Windows und mit echter LiveU-Hardware steht noch aus.

[![Desktop-Regie mit grüner Eingangsvorschau, rotem Programmausgang, zwei Ausgabeprofilen und fünf Sekunden Verzögerung](docs/regie.jpg)](docs/regie.jpg)

## Funktionen

| Aufgabe | Was du in der Regie tun kannst |
| :--- | :--- |
| **Bild vorbereiten** | Eine OBS-Szene auswählen, in der grünen Vorschau prüfen und mit **TAKE** auf Programm schalten. Die Szenensperre verhindert weitere Wechsel über ueStreamHub. |
| **Mehrere Ziele bedienen** | H.264/AAC-Profile für Quer- und Hochformat anlegen und per RTMP, RTMPS oder SRT verteilen. Jedes Ziel hat eine eigene Warteschlange und verbindet sich bei Fehlern selbst wieder. |
| **Ausfälle überbrücken** | Ein lokales Video als Ersatz hinterlegen oder auf das stumme Ersatzbild wechseln. Im Simulator lässt sich das Eingangssignal gezielt unterbrechen und wiederherstellen. |
| **Verzögert senden** | Pro Server 0 bis 300 Sekunden Wartezeit einstellen. Der rote Monitor zeigt Stichproben der lokalen Ausgabe des ersten Profils. |
| **Verbindung prüfen** | Bitrate, Puffer, Speicherplatz, Meldungen und Neustarts der Ausgänge beobachten. Mit MediaMTX kommen SRT-Paketzähler hinzu. |
| **Im Team arbeiten** | Vier Rollen vergeben, am Smartphone eingreifen, eine Tonprobe hören und Twitch- und YouTube-Nachrichten gemeinsam lesen. |
| **Aufzeichnen** | Das Kamerasignal als Clean Feed über MediaMTX oder das verzögerte Programm je Profil speichern. Eine Speicherreserve begrenzt die Aufnahme. |

> [!IMPORTANT]
> In dieser Alpha verwerfen **Privacy** und **Emergency Dump** beide die lokale Warteschlange und starten die Ausgabeprozesse neu. Dabei kann die Plattformverbindung abbrechen. Bereits übertragene Inhalte lassen sich nicht zurückholen. Für vertrauliche oder unbeaufsichtigte Sendungen ist die Alpha noch nicht freigegeben.

## Screenshots

<table>
  <tr>
    <td width="29%" valign="top">
      <a href="docs/mobile.jpg"><img src="docs/mobile.jpg" width="100%" alt="Smartphone-Regie mit Privacy, Emergency Dump und beiden Monitoren"></a>
    </td>
    <td width="71%" valign="top">
      <h3>Unterwegs eingreifen</h3>
      <p>Auf dem Smartphone liegen Privacy und Emergency Dump direkt über den Monitoren. Mit <strong>Bilder aus</strong> sparst du mobile Daten und behältst die Steuerung im Blick.</p>
      <h3>Ein Funkloch erkennen</h3>
      <a href="docs/status.jpg"><img src="docs/status.jpg" width="100%" alt="Status während eines simulierten Signalausfalls. Beide Profile geben das Ersatzbild aus."></a>
      <p>Hier ist das Testsignal unterbrochen. Beide Profile zeigen <strong>Ersatzbild</strong>, die lokalen Ausgaben laufen weiter. Die SRT-Zähler bleiben in der Simulation leer.</p>
    </td>
  </tr>
</table>

Alle Aufnahmen stammen aus dem lokalen Simulator. Klick auf ein Bild, um es in voller Größe zu öffnen.

## Installation

Der erste Durchlauf erzeugt ein bewegtes Testbild mit Ton und zwei lokalen Ausgaben. Du brauchst dafür weder OBS noch MediaMTX, LiveU oder einen Plattform-Account.

### 1. Werkzeuge vorbereiten

| Werkzeug | Voraussetzung |
| :--- | :--- |
| [Git](https://git-scm.com/downloads) | Zum Herunterladen des Projekts |
| [Rust mit Cargo](https://rustup.rs/) | Rust 1.90 oder neuer und ein C/C++-Compiler für SQLite |
| [Node.js mit npm](https://nodejs.org/en/download) | Node.js 22.12 oder neuer für das Dashboard |
| [FFmpeg](https://ffmpeg.org/download.html) | Mit FFprobe, libx264, AAC und lavfi. Für den späteren Sendebetrieb zusätzlich SRT und RTSP. |

<details>
<summary><strong>macOS · Beispiel mit Homebrew</strong></summary>

Falls die Apple Command Line Tools fehlen, führe zuerst den folgenden Befehl aus und schließe die Installation ab.

```sh
xcode-select --install
```

Mit vorhandenem [Homebrew](https://brew.sh/de/) kannst du die Werkzeuge anschließend installieren. Wenn du Rust bereits über rustup verwaltest, lass das Paket <code>rust</code> weg.

```sh
brew install git rust node ffmpeg-full
export PATH="$(brew --prefix ffmpeg-full)/bin:$PATH"
rustc --version
cargo --version
node --version
npm --version
ffmpeg -version
ffprobe -version
ffmpeg -hide_banner -encoders | grep -E 'libx264|h264_videotoolbox'
ffmpeg -hide_banner -protocols | grep -w srt
```

Die Befehle verwenden <a href="https://formulae.brew.sh/formula/ffmpeg-full">ffmpeg-full</a> für SRT. Wiederhole die PATH-Zeile bei Bedarf in neuen Terminalfenstern. Für den Schnellstart muss <code>libx264</code> in der Liste stehen. Starte zuerst mit der unveränderten Beispielkonfiguration. Wie du danach VideoToolbox testest, steht im <a href="docs/BETRIEB.md">Betriebsleitfaden</a>.

</details>

### 2. Projekt herunterladen und bauen

In einem neuen Arbeitsverzeichnis unter macOS oder Linux ausführen. Verwende für den ersten Test eine frische Kopie, damit keine ältere Sendekonfiguration aktiv ist.

```sh
git clone https://github.com/Intracy/ueStreamHub.git
cd ueStreamHub
cp -n config.example.json config.json
(cd web && npm ci && npm run build)
cargo build --locked
```

Der erste Build lädt die Abhängigkeiten und kompiliert den Server. Wenn alles fertig ist, findest du das Dashboard unter `web/dist/` und den Server unter `target/debug/`.

### 3. Regie starten

Bleib im Projektverzeichnis. Der folgende Befehl erzeugt einen zufälligen Owner-Schlüssel für deine aktuelle Shell. Kopiere ihn für die Anmeldung und halte ihn privat.

```sh
export HUB_OWNER="$(openssl rand -hex 32)"
printf '%s\n' "$HUB_OWNER"
cargo run --locked
```

<details>
<summary><strong>Windows · Schritte 2 und 3 mit PowerShell</strong> (experimentell)</summary>

Verwende Rust mit der MSVC-Toolchain und die Visual Studio Build Tools mit C++-Unterstützung. Git, Node.js, npm, FFmpeg und FFprobe müssen im Suchpfad liegen.

```powershell
git clone https://github.com/Intracy/ueStreamHub.git
Set-Location ueStreamHub
if (!(Test-Path config.json)) { Copy-Item config.example.json config.json }
Push-Location web
npm ci
npm run build
Pop-Location
cargo build --locked
$env:HUB_OWNER = [guid]::NewGuid().ToString("N")
$env:HUB_OWNER
cargo run --locked
```

</details>

### 4. Den ersten Ausfall testen

1. Öffne **[127.0.0.1:8787](http://127.0.0.1:8787)** auf dem Server, gib den Owner-Schlüssel ein und wähle **Verbinden**.
2. Prüfe, dass oben **Simulation** steht. Klicke auf **Test starten**.
3. Links erscheint das Testbild. Rechts folgt es nach der eingestellten Wartezeit von fünf Sekunden plus Verarbeitungszeit. Vergleiche die Zeitangaben im Bild.
4. Wähle **Ausfall simulieren**. Sobald der Puffer leer ist, wechseln beide Profile auf **Ersatzbild**. Unter **Status** siehst du die Meldungen dazu.
5. Klicke auf **Signal wiederherstellen**. Warte, bis beide Profile wieder **Programm** anzeigen.
6. Beende die Ausgabe mit **Stopp** und danach den Server im Terminal mit <kbd>Ctrl</kbd> + <kbd>C</kbd>.

Die Testdateien liegen unter `runtime/test-*.ts`. Sie wachsen bis zum Stopp oder bis zur Speicherreserve. Lösche nicht mehr benötigte Testdateien nach der Prüfung selbst.

## Vom Test zur Kamera

| Du möchtest … | Nächster Schritt |
| :--- | :--- |
| den LiveU Solo PRO mit OBS verbinden | [Kamera, MediaMTX und OBS einrichten](docs/BETRIEB.md#liveu-und-obs) |
| einen SRT-Sender direkt testen | [Lokale SRT-Strecke aufbauen](docs/BETRIEB.md#direkter-srt-test) |
| Auflösung, Ersatzvideo und Verzögerung ändern | [Profile und Medien konfigurieren](docs/BETRIEB.md#profile-und-medien) |
| dein Team und das Smartphone einrichten | [Rollen, Fernzugriff und Chat](docs/BETRIEB.md#zugriff-und-chat) |
| an der Software mitarbeiten | [Tests ausführen](docs/BETRIEB.md#tests) · [Architektur und offene Arbeiten](STATUS.md) |

## Häufige Fragen

<details>
<summary><strong>Warum bleibt das Programmfenster zuerst dunkel?</strong></summary>

Der Puffer füllt sich. Prüfe unter <strong>Status</strong>, ob die Segmentzahl steigt. Bleibt sie bei null, prüfe die Meldungen, die freie Speicherreserve und den Encoder mit <code>cargo run --locked -- benchmark</code>.

</details>

<details>
<summary><strong>Warum fehlt der TAKE-Button?</strong></summary>

TAKE gehört zum OBS-Betrieb und ist für Owner und Producer vorgesehen. In der Simulation und im direkten SRT-Modus siehst du zwischen den Monitoren die eingestellte Verzögerung.

</details>

<details>
<summary><strong>Wie starte ich nach einem Neustart wieder?</strong></summary>

Öffne das Projektverzeichnis und wiederhole Schritt 3. Ein neuer Schlüssel ersetzt den bisherigen Zugang. Eine aktive Privacy-Sperre bleibt erhalten, bis der Owner sie in der Regie freigibt.

</details>

<details>
<summary><strong>Die Regie öffnet sich auf dem Smartphone nicht. Warum?</strong></summary>

Die Adresse 127.0.0.1 verweist immer auf das Gerät, an dem du gerade sitzt. Richte für das Smartphone den <a href="docs/BETRIEB.md#zugriff-und-chat">geschützten Fernzugriff</a> ein. Gib Port 8787 nicht direkt ins Internet frei.

</details>
