use eframe::egui;
use rspotify::{
    model::{SearchResult, SearchType},
    prelude::*,
    ClientCredsSpotify, Credentials,
};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    YouTubeMusic,
    Spotify,
}

#[derive(Clone, Debug)]
struct TrackItem {
    title: String,
    artist: String,
    id: String,
    source: Source,
}

enum AppEvent {
    SearchResults(Vec<TrackItem>, String),
    Status(String),
    ResolvedVideoId(TrackItem, String),
}

struct MusicApp {
    query: String,
    selected_source: Source,
    tracks: Vec<TrackItem>,
    status: String,
    volume: f32,
    is_paused: bool,
    mpv_process: Option<Child>,
    rp_client: Arc<rustypipe::client::RustyPipe>,
    rt: tokio::runtime::Runtime,
    tx: mpsc::Sender<AppEvent>,
    rx: mpsc::Receiver<AppEvent>,
}

impl MusicApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, rx) = mpsc::channel();
        let rt = tokio::runtime::Runtime::new().expect("Impossibile avviare runtime Tokio");

        Self {
            query: String::new(),
            selected_source: Source::YouTubeMusic,
            tracks: Vec::new(),
            status: "Pronto".to_string(),
            volume: 80.0,
            is_paused: false,
            mpv_process: None,
            rp_client: Arc::new(rustypipe::client::RustyPipe::new()),
            rt,
            tx,
            rx,
        }
    }

    fn send_mpv_cmd(&mut self, json_cmd: &str) {
        let p=if cfg!(windows){r"\\.\pipe\music_mpv"}else{"/tmp/music_mpv.sock"};#[cfg(unix)]if let Ok(mut s)=std::os::unix::net::UnixStream::connect(p){let _=std::io::Write::write_all(&mut s,format!("{}\n",json_cmd).as_bytes());}#[cfg(windows)]if let Ok(mut f)=std::fs::OpenOptions::new().write(true).open(p){let _=std::io::Write::write_all(&mut f,format!("{}\n",json_cmd).as_bytes());}
    }

    fn stop_playback(&mut self) {
        if let Some(mut child) = self.mpv_process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.is_paused = false;
    }

    fn start_mpv(&mut self, track: &TrackItem, video_id: &str) {
        self.stop_playback();
        let watch_url = format!(concat!("https://youtube.com", "/watch?v={}"), video_id);
        let vol_arg = format!("--volume={}", self.volume);

        match Command::new("mpv")
        .args([
            "--no-video",
            "--ytdl-format=bestaudio/best",
            "--ytdl-raw-options=no-playlist=",
            &format!("--input-ipc-server={}",if cfg!(windows){r"\\.\pipe\music_mpv"}else{"/tmp/music_mpv.sock"}),
            &vol_arg,
            &watch_url,
        ])
        .stdin(Stdio::piped())
        .spawn()
        {
            Ok(child) => {
                self.mpv_process = Some(child);
                self.is_paused = false;
                self.status = format!("▶ {} - {}", track.title, track.artist);
            }
            Err(e) => {
                self.status = format!("Errore avvio mpv (verifica che sia nel PATH): {}", e);
            }
        }
    }

    fn trigger_search(&mut self) {
        let query = self.query.trim().to_string();
        if query.is_empty() {
            return;
        }

        self.status = format!("Ricerca '{}' in corso...", query);
        let source = self.selected_source;
        let tx = self.tx.clone();
        let rp = self.rp_client.clone();

        self.rt.spawn(async move {
            match source {
                Source::YouTubeMusic => match rp.query().music_search_tracks(&query).await {
                    Ok(res) => {
                        let items: Vec<TrackItem> = res
                        .items
                        .items
                        .into_iter()
                        .take(20)
                        .map(|t| TrackItem {
                            title: t.name,
                            artist: t
                            .artists
                            .first()
                            .map(|a| a.name.clone())
                            .unwrap_or_else(|| "Artista sconosciuto".to_string()),
                             id: t.id,
                             source: Source::YouTubeMusic,
                        })
                        .collect();
                        let msg = format!("Trovati {} brani su YouTube Music", items.len());
                        let _ = tx.send(AppEvent::SearchResults(items, msg));
                    }
                    Err(e) => {
                        let _ = tx.send(AppEvent::Status(format!("Errore YT Music: {}", e)));
                    }
                },
                Source::Spotify => {
                    let creds = match Credentials::from_env() {
                        Some(c) => c,
                      None => {
                          let _ = tx.send(AppEvent::Status(
                              "Imposta RSPOTIFY_CLIENT_ID e RSPOTIFY_CLIENT_SECRET".to_string(),
                          ));
                          return;
                      }
                    };

                    let spotify = ClientCredsSpotify::new(creds);
                    if let Err(e) = spotify.request_token().await {
                        let _ = tx.send(AppEvent::Status(format!("Errore token Spotify: {}", e)));
                        return;
                    }

                    match spotify
                    .search(&query, SearchType::Track, None, None, Some(20), None)
                    .await
                    {
                        Ok(SearchResult::Tracks(page)) => {
                            let items: Vec<TrackItem> = page
                            .items
                            .into_iter()
                            .map(|t| TrackItem {
                                title: t.name,
                                artist: t
                                .artists
                                .first()
                                .map(|a| a.name.clone())
                                .unwrap_or_else(|| "Artista sconosciuto".to_string()),
                                 id: String::new(),
                                 source: Source::Spotify,
                            })
                            .collect();
                            let msg = format!("Trovati {} brani su Spotify", items.len());
                            let _ = tx.send(AppEvent::SearchResults(items, msg));
                        }
                        Ok(_) => {}
                        Err(e) => {
                            let _ = tx.send(AppEvent::Status(format!("Errore Spotify: {}", e)));
                        }
                    }
                }
            }
        });
    }

    fn play_track(&mut self, track: TrackItem) {
        self.status = format!("Caricamento: {}...", track.title);
        match track.source {
            Source::YouTubeMusic => {
                let id = track.id.clone();
                self.start_mpv(&track, &id);
            }
            Source::Spotify => {
                let tx = self.tx.clone();
                let rp = self.rp_client.clone();
                let match_query = format!("{} {}", track.title, track.artist);

                self.rt.spawn(async move {
                    match rp.query().music_search_tracks(&match_query).await {
                        Ok(res) => {
                            if let Some(first) = res.items.items.into_iter().next() {
                                let _ = tx.send(AppEvent::ResolvedVideoId(track, first.id));
                            } else {
                                let _ = tx.send(AppEvent::Status(
                                    "Nessun flusso audio corrispondente trovato".to_string(),
                                ));
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::Status(format!("Errore matching: {}", e)));
                        }
                    }
                });
            }
        }
    }
}

impl eframe::App for MusicApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                AppEvent::SearchResults(items, msg) => {
                    self.tracks = items;
                    self.status = msg;
                }
                AppEvent::Status(msg) => {
                    self.status = msg;
                }
                AppEvent::ResolvedVideoId(track, id) => {
                    self.start_mpv(&track, &id);
                }
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("source_combo")
                .selected_text(match self.selected_source {
                    Source::YouTubeMusic => "YouTube Music",
                    Source::Spotify => "Spotify Free",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.selected_source,
                        Source::YouTubeMusic,
                        "YouTube Music",
                    );
                    ui.selectable_value(
                        &mut self.selected_source,
                        Source::Spotify,
                        "Spotify Free",
                    );
                });

                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Cerca brano o artista...")
                    .desired_width(ui.available_width() - 75.0),
                );

                if (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || ui.button("Cerca").clicked()
                    {
                        self.trigger_search();
                    }
            });
            ui.separator();
            let mut clicked_track = None;
            egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 45.0)
            .show(ui, |ui| {
                for track in &self.tracks {
                    ui.group(|ui| {
                        ui.set_width(ui.available_width());
                        let btn = ui.selectable_label(
                            false,
                            format!("{} — {}", track.title, track.artist),
                        );
                        if btn.clicked() {
                            clicked_track = Some(track.clone());
                        }
                    });
                }
            });
            if let Some(track) = clicked_track {
                self.play_track(track);
            }
            ui.separator();
            ui.horizontal(|ui| {
                let pause_label = if self.is_paused { "Riprendi" } else { "Pausa" };
                if ui.button(pause_label).clicked() && self.mpv_process.is_some() {
                    self.is_paused = !self.is_paused;
                    let cmd = format!(r#"{{"command": ["set_property", "pause", {}]}}"#, self.is_paused);
                    self.send_mpv_cmd(&cmd);
                    self.status = if self.is_paused {
                        "⏸ In pausa".to_string()
                    } else {
                        "▶ Riproduzione ripresa".to_string()
                    };
                }
                if ui.button("Stop").clicked() {
                    self.stop_playback();
                    self.status = "Riproduzione fermata".to_string();
                }
                ui.label("Vol:");
                if ui
                    .add(egui::Slider::new(&mut self.volume, 0.0..=100.0).show_value(false))
                    .changed()
                    {
                        let cmd = format!(r#"{{"command": ["set_property", "volume", {}]}}"#, self.volume);
                        self.send_mpv_cmd(&cmd);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(&self.status);
                    });
            });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_playback();
    }
}
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([620.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Music",
        options,
        Box::new(|cc| Ok(Box::new(MusicApp::new(cc)))),
    )
}
