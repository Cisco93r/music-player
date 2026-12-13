# Music

Lettore musicale desktop leggero e multipiattaforma scritto in **Rust** (`eframe` / `egui`), compatibile con **Linux, Windows e macOS**, con supporto a **YouTube Music** e **Spotify Free**.

## Funzionalità
- **Ricerca brani** su YouTube Music e catalogo Spotify Free.
- **Riproduzione audio immediata** senza video tramite `mpv` e `yt-dlp`.
- **Controlli live:** Pausa / Riprendi, Stop e regolazione Volume in tempo reale.
- **Configurazione grafica (`⚙`):** Salvataggio automatico di `Client ID` e `Client Secret` di Spotify nella cartella di configurazione di sistema.

## Installazione ed esecuzione

### Windows
1. Scarica `music-windows-x86_64.zip` dalla sezione **Releases**.
2. Estrai tutto il contenuto della cartella (`music.exe`, `mpv.exe`, `yt-dlp.exe` devono restare nella stessa cartella).
3. Avvia `music.exe`.

### Linux (Manjaro / Arch / Debian / Ubuntu)
1. Installa i requisiti audio (`mpv` e `yt-dlp`):
   - **Manjaro / Arch:** `sudo pacman -S mpv yt-dlp`
   - **Ubuntu / Debian:** `sudo apt install mpv yt-dlp`
2. Scarica `music-linux-x86_64.tar.gz` dalla sezione **Releases**, estrailo ed esegui `./music`.

### macOS (Apple Silicon)
1. Installa i requisiti audio con Homebrew:
   ```bash
   brew install mpv yt-dlp
   ```
2. Scarica `music-macos-apple-silicon.tar.gz` dalla sezione **Releases**, estrailo ed esegui `./music`.

## Configurazione Spotify Free
1. Accedi a [Spotify for Developers](https://spotify.com) con il tuo account Spotify Free.
2. Crea una nuova app (**Create app**) selezionando **Web API** e imposta come Redirect URI `http://127.0.0`.
3. Copia **Client ID** e **Client Secret**.
4. Apri **Music**, clicca sull'icona **`⚙`** in alto a destra, incolla le due chiavi e premi **Salva**.

## Compilazione manuale da sorgente
```bash
git clone <URL_DEL_TUO_REPOSITORY>
cd music
cargo run --release
```
