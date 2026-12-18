# Abnahmeprotokoll und Grenzen der Alpha

## Signalweg

Kamera → LiveU LRT → SRT → MediaMTX camera → OBS → MediaMTX program →
je Profil ein FFmpeg-Prozess → H.264/AAC-Segmente → Rust-Verzögerung und
Ersatzwahl → begrenzte Warteschlange pro Ziel → FFmpeg-Worker.
Die Worker kopieren Video, synchronisieren und codieren Audio erneut. Die lokale
Dateiausgabe und die externe Ausgabe verwenden denselben Umschalter.
Der optionale direkte SRT-Pfad und die Testquelle ersetzen den OBS-Eingang.

Bei drei fehlenden Zähleranstiegen verliert camera die Freigabe, bei drei Anstiegen
kommt sie wieder. Das ist eine Heuristik. Fülldaten oder ein eingefrorenes Bild mit
fortlaufendem Datenstrom erkennt sie nicht. Die SRT-Pakete beziehen sich auf die
Verbindung zum Server. Mobilfunkwerte einzelner SIMs liegen nicht vor.
Die Reichweite der Szenensperre beschränkt sich auf Befehle über ueStreamHub.
Manuelle Aktionen in OBS selbst bleiben möglich.

## Getestet unter Linux, Software-Encoding

- Rust-Tests prüfen Zeitstempel, Rollen, Privacy-Sperre, Simulationsgrenze,
  Metriken und IRC-Nachrichten.
- tests/smoke.py startet zwei Profile in einem temporären Verzeichnis,
  ruft Bild und Ton ab, schaltet zwischen Programm und Ersatz, löst Dump aus,
  prüft die Vorschau-Sperre und decodiert beide Transportstreams mit FFmpeg.
- tests/srt.py sendet echtes SRT über Loopback, liest einen SRT-Ausgang und prüft
  einen zweiten absichtlich gestörten RTMP-Ausgang. Kein externer Dienst beteiligt.
- React-Build und lokaler Chromium-Test bei 390 px Breite mit Simulation, Login,
  Start, Bildvorschau, Emergency Dump und Stopp.

## Noch nicht für vertrauliche oder unbeaufsichtigte Sendungen freigegeben

Privacy und Emergency Dump verwerfen in dieser Version beide die lokale Warteschlange
und starten die Ausgabeprozesse neu. Plattformen können die Sitzung dabei beenden.
Ein API-Erfolg bestätigt den Steuerzustand, nicht die Ausstrahlung. Daten in Transport-
und Plattformpuffern können weiterhin erscheinen. Es gibt keinen Ende-zu-Ende-Nachweis
für die Unterdrückung einzelner Frames. Das Programm vor der Wiederfreigabe in OBS
kontrollieren. Die Profilprozesse haben unabhängige Takte. Das Umschalten zwischen
Profilen erfolgt nicht framegenau. Keine garantierte Lückenfreiheit.

Private temporäre TS-Segmente werden während des Betriebs auf dem Datenträger
zwischengespeichert. Aktive Aufnahme, Systemabsturz oder ein erzwungener Abbruch
können Dateien zurücklassen. Die URL eines FFmpeg-Ziels kann in lokalen Prozesslisten
sichtbar sein. Nur auf einem vertrauenswürdigen, zugriffsgeschützten Host testen.
Keine Schlüssel in Git, öffentliche Logs oder Screenshots aufnehmen.

## Offene Entwicklungsarbeit

1. Markierte Frames und Ton vor und nach jedem Dump auf allen realen Ausgängen messen.
   Getrennte Ausgabeprozesse ohne Sitzungsabbruch und gemeinsame Medienuhr entwickeln.
   Eingabeüberwachung auf Standbild, Stille und Decoderfehler erweitern.
2. LiveU, MediaMTX und OBS auf Apple Silicon gemeinsam abnehmen. FFmpeg codiert aktuell
   das OBS-Programm erneut. Native Übergabe, Lastmessung, spezialisierte vertikale
   Komposition statt mittigem Beschnitt und automatische Profilwahl fehlen.
3. Wiederherstellung startet Quell- und Zielprozesse neu. OBS-Watchdog,
   Login-/Boot-Dienste, abgesicherter automatischer Sendestart, Windows-Validierung,
   echte 72-Stunden-Tests und signierte Installer stehen aus.
4. Ein Schlüssel pro Rolle. Individuelle Konten und Rechte, sichere Schlüsselablage,
   MFA, Sitzungswiderruf und gehärteter externer Zugang stehen aus. Die Diagnose ist
   ein JSON-Schnappschuss. Export vor Weitergabe prüfen.
5. Audio ist eine einsekündige Programmprobe. Separates Abhören der Quellen, laufende
   WebRTC-Vorschau, Playlist, autorisierte Twitch-Clips, weitere Chatdienste und
   Moderation, Plattformbestätigung, Archivregeln und differenzierte Netzsimulation fehlen.
6. Geplante Protokolladapter über die dokumentierten Pfade hinaus sind nicht abgenommen.
   Das optionale Cloud-Relay bleibt eine spätere Erweiterung ohne aktive Verbindung.
