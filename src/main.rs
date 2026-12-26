#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod runner;
mod theme;

use std::path::Path;
use std::time::Duration;

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, TextEdit, Vec2};

use config::{AppConfig, Quality, VoiceMode, detect_lan_ip, validate_player_name};
use runner::{ManagedClient, ManagedServer, ProbeStatus, ServerProbe, ServerState};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Server,
    Settings,
}

struct OpenHlLanApp {
    cfg: AppConfig,
    tab: Tab,
    server: ManagedServer,
    client: ManagedClient,
    probe: ServerProbe,
    console_input: String,
    toast: Option<(String, bool)>,
    auto_scroll_server: bool,
    auto_scroll_client: bool,
}

impl OpenHlLanApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        let cfg = AppConfig::load();
        Self {
            cfg,
            tab: Tab::Play,
            server: ManagedServer::new(),
            client: ManagedClient::new(),
            probe: ServerProbe::new(),
            console_input: String::new(),
            toast: None,
            auto_scroll_server: true,
            auto_scroll_client: true,
        }
    }

    fn set_ok(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), false));
    }

    fn set_err(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), true));
    }

    fn save_cfg_silent(&mut self) {
        let _ = self.cfg.save();
    }

    fn ui_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("OpenHL LAN-Launcher")
                        .size(23.0)
                        .strong()
                        .color(theme::GOLD_TEXT),
                );
                ui.label(
                    RichText::new("Direktes Spielen im Heimnetz - ohne openhl.app und ohne Login")
                        .size(13.0)
                        .color(theme::TEXT_MUTED),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let os_label = if cfg!(windows) { "Windows x64" } else { "Linux x64" };
                ui.label(
                    RichText::new(format!("v1.0.13 · {os_label}"))
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                );
            });
        });

        ui.add_space(10.0);

        ui.horizontal(|ui| {
            let server_state = self.server.shared.lock().unwrap().state.clone();
            let server_dot = match server_state {
                ServerState::Ready => " (Online)",
                ServerState::Starting => " (Startet...)",
                _ => "",
            };

            self.tab_button(ui, Tab::Play, "Spielen");
            self.tab_button(ui, Tab::Server, &format!("LAN-Server{server_dot}"));
            self.tab_button(ui, Tab::Settings, "Einstellungen & Logs");
        });

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(6.0);
    }

    fn tab_button(&mut self, ui: &mut egui::Ui, tab: Tab, label: &str) {
        let active = self.tab == tab;
        let text = if active {
            RichText::new(label).strong().color(theme::GOLD_TEXT)
        } else {
            RichText::new(label).color(theme::TEXT_MUTED)
        };
        let fill = if active {
            egui::Color32::from_rgb(44, 52, 76)
        } else {
            egui::Color32::from_rgb(24, 30, 46)
        };
        let stroke = if active {
            egui::Stroke::new(1.2_f32, theme::GOLD)
        } else {
            egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
        };
        if ui
            .add(
                egui::Button::new(text)
                    .fill(fill)
                    .stroke(stroke)
                    .min_size(Vec2::new(140.0, 34.0)),
            )
            .clicked()
        {
            self.tab = tab;
        }
    }

    fn ui_play_tab(&mut self, ui: &mut egui::Ui) {
        let server_state_local = self.server.shared.lock().unwrap().state.clone();
        let probe = self.probe.current();

        // Statuskarte: Server-Erreichbarkeit
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_color, title, sub) = if matches!(server_state_local, ServerState::Ready)
                    && self.cfg.server_addr.trim()
                        == format!("{}:{}", self.cfg.server_bind_ip.trim(), self.cfg.server_port)
                {
                    (
                        theme::GREEN,
                        "Lokaler LAN-Server ist bereit",
                        format!("Läuft auf diesem PC ({})", self.cfg.server_addr.trim()),
                    )
                } else {
                    match probe {
                        ProbeStatus::Online(ms) => (
                            theme::GREEN,
                            "LAN-Server erreichbar",
                            format!("{} antwortet ({ms} ms)", self.cfg.server_addr.trim()),
                        ),
                        ProbeStatus::Checking => (
                            theme::AMBER,
                            "Prüfe Server-Erreichbarkeit...",
                            self.cfg.server_addr.trim().to_owned(),
                        ),
                        ProbeStatus::Offline => (
                            theme::RED,
                            "LAN-Server derzeit nicht erreichbar",
                            format!(
                                "Starte zuerst den Server auf dem Host-PC ({})",
                                self.cfg.server_addr.trim()
                            ),
                        ),
                        ProbeStatus::Unknown => (
                            theme::TEXT_MUTED,
                            "Server-Status unbekannt",
                            self.cfg.server_addr.trim().to_owned(),
                        ),
                    }
                };

                paint_status_dot(ui, dot_color);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).strong().color(theme::TEXT_PRIMARY));
                    ui.label(RichText::new(sub).size(12.5).color(theme::TEXT_MUTED));
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Neu prüfen").clicked() {
                        self.probe.maybe_refresh(&self.cfg.server_addr, true);
                    }
                });
            });
        });

        ui.add_space(10.0);

        // Hauptkarte: Verbindung & Optionen
        theme::card_frame().show(ui, |ui| {
            ui.label(RichText::new("Verbindung & Spieler").strong().size(16.0).color(theme::GOLD_TEXT));
            ui.add_space(6.0);

            egui::Grid::new("play_grid")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .min_col_width(150.0)
                .show(ui, |ui| {
                    ui.label("Spielername:");
                    let r = ui.add(
                        TextEdit::singleline(&mut self.cfg.player_name)
                            .desired_width(280.0)
                            .hint_text("z. B. Harry oder Hermine"),
                    );
                    if r.changed() {
                        self.save_cfg_silent();
                    }
                    ui.end_row();

                    ui.label("LAN-Server (IP:Port):");
                    let r = ui.add(
                        TextEdit::singleline(&mut self.cfg.server_addr)
                            .desired_width(280.0)
                            .hint_text("z. B. 192.168.1.10:5000"),
                    );
                    if r.changed() {
                        self.save_cfg_silent();
                    }
                    ui.end_row();

                    ui.label("Grafik-Qualität:");
                    egui::ComboBox::from_id_salt("quality_combo")
                        .selected_text(self.cfg.quality.label())
                        .width(280.0)
                        .show_ui(ui, |ui| {
                            for q in Quality::ALL {
                                if ui.selectable_value(&mut self.cfg.quality, q, q.label()).changed() {
                                    self.save_cfg_silent();
                                }
                            }
                        });
                    ui.end_row();

                    ui.label("Voice-Chat:");
                    egui::ComboBox::from_id_salt("voice_combo")
                        .selected_text(self.cfg.voice_mode.label())
                        .width(280.0)
                        .show_ui(ui, |ui| {
                            for v in VoiceMode::ALL {
                                if ui.selectable_value(&mut self.cfg.voice_mode, v, v.label()).changed() {
                                    self.save_cfg_silent();
                                }
                            }
                        });
                    ui.end_row();
                });

            ui.add_space(6.0);
            let name_check = validate_player_name(&self.cfg.player_name);
            if let Err(err) = &name_check {
                ui.label(RichText::new(format!("Hinweis: {err}")).color(theme::AMBER).size(13.0));
            }
            let client_exists = Path::new(self.cfg.client_exe.trim()).is_file();
            if !client_exists {
                ui.label(
                    RichText::new("openhl wurde noch nicht gefunden - bitte Pfad unter 'Einstellungen & Logs' prüfen.")
                        .color(theme::RED)
                        .size(13.0),
                );
            }

            ui.add_space(12.0);

            let client_running = self.client.is_running();
            let running_label = self.client.shared.lock().unwrap().running_label.clone();

            ui.horizontal(|ui| {
                let can_play = name_check.is_ok() && client_exists && !client_running;
                let play_btn = ui.add_enabled(
                    can_play,
                    theme::primary_button("   Ins Spiel verbinden (ohne Login)   ")
                        .min_size(Vec2::new(310.0, 44.0)),
                );
                if play_btn.clicked() {
                    self.save_cfg_silent();
                    match self.client.launch_play(&self.cfg) {
                        Ok(()) => self.set_ok("OpenHL wird gestartet und verbindet direkt mit dem LAN-Server..."),
                        Err(e) => self.set_err(e),
                    }
                }

                if let Some(lbl) = running_label {
                    ui.label(RichText::new(format!("Aktiv: {lbl}")).color(theme::GREEN));
                }
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(client_exists && !client_running, egui::Button::new("Charakter-Editor"))
                    .clicked()
                {
                    self.save_cfg_silent();
                    match self.client.launch_creator(&self.cfg) {
                        Ok(()) => self.set_ok("Charakter-Editor gestartet."),
                        Err(e) => self.set_err(e),
                    }
                }

                if ui
                    .add_enabled(client_exists && !client_running, egui::Button::new("Cache vorbereiten (Erststart)"))
                    .clicked()
                {
                    self.save_cfg_silent();
                    match self.client.launch_prepare(&self.cfg) {
                        Ok(()) => {
                            self.set_ok("Cache-Vorbereitung läuft - Fortschritt siehe Tab 'Einstellungen & Logs'.");
                            self.tab = Tab::Settings;
                        }
                        Err(e) => self.set_err(e),
                    }
                }

                if ui
                    .add_enabled(client_exists && !client_running, egui::Button::new("System-Check (doctor)"))
                    .clicked()
                {
                    self.save_cfg_silent();
                    match self.client.launch_doctor(&self.cfg) {
                        Ok(()) => {
                            self.set_ok("System-Check gestartet - Ausgabe siehe Tab 'Einstellungen & Logs'.");
                            self.tab = Tab::Settings;
                        }
                        Err(e) => self.set_err(e),
                    }
                }
            });
        });

        ui.add_space(10.0);

        // Merkhilfe-Karte
        theme::card_frame().show(ui, |ui| {
            ui.label(RichText::new("Kurzhilfe im Spiel").strong().color(theme::GOLD_TEXT));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (key, desc) in [
                    ("F12", "Charakter-Editor"),
                    ("V", "Push-to-Talk"),
                    ("F1", "Voice-Einstellungen"),
                    ("Enter", "Textchat (/w, /g)"),
                    ("J", "Quest-Journal"),
                    ("F6/F7", "Qualität / Belichtung"),
                ] {
                    ui.label(RichText::new(format!("[{key}]")).monospace().color(theme::GOLD));
                    ui.label(RichText::new(desc).color(theme::TEXT_MUTED));
                    ui.add_space(8.0);
                }
            });
        });
    }

    fn ui_server_tab(&mut self, ui: &mut egui::Ui) {
        let server_exists = Path::new(self.cfg.server_exe.trim()).is_file();
        let is_running = self.server.is_running();
        let (state, players, listening) = {
            let s = self.server.shared.lock().unwrap();
            (s.state.clone(), s.players_online, s.listening_addr.clone())
        };

        // Host-Steuerung
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_color, status_text) = match &state {
                    ServerState::Ready => (
                        theme::GREEN,
                        format!(
                            "Server online ({}) · {} Spieler",
                            listening.as_deref().unwrap_or(""),
                            players.unwrap_or(0)
                        ),
                    ),
                    ServerState::Starting => (theme::AMBER, "Server startet & lädt Schloss-Kollision...".into()),
                    ServerState::Stopping => (theme::AMBER, "Server speichert und fährt herunter...".into()),
                    ServerState::Stopped => (theme::TEXT_MUTED, "Server gestoppt".into()),
                    ServerState::Failed(e) => (theme::RED, format!("Server-Fehler: {e}")),
                };

                paint_status_dot(ui, dot_color);
                ui.label(RichText::new(status_text).strong().size(15.5));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let share = format!("{}:{}", self.cfg.server_bind_ip.trim(), self.cfg.server_port);
                    if ui.button("LAN-Adresse kopieren").clicked() {
                        ui.ctx().copy_text(share.clone());
                        self.set_ok(format!("In Zwischenablage kopiert: {share}"));
                    }
                });
            });

            ui.add_space(8.0);

            if !server_exists {
                ui.label(
                    RichText::new(
                        "Auf diesem PC wurde keine openhl-server-Datei gefunden. Für einen reinen Spiel-Client ist das normal - der Server läuft auf dem Host-PC.",
                    )
                    .color(theme::TEXT_MUTED),
                );
                return;
            }

            ui.horizontal_wrapped(|ui| {
                ui.label("Bind-IP:");
                let r1 = ui.add_enabled(
                    !is_running,
                    TextEdit::singleline(&mut self.cfg.server_bind_ip).desired_width(130.0),
                );
                ui.label("Port:");
                let mut port_str = self.cfg.server_port.to_string();
                let r2 = ui.add_enabled(
                    !is_running,
                    TextEdit::singleline(&mut port_str).desired_width(64.0),
                );
                if r2.changed() {
                    if let Ok(p) = port_str.trim().parse::<u16>() {
                        if p > 0 {
                            self.cfg.server_port = p;
                            self.save_cfg_silent();
                        }
                    }
                }
                ui.label("Name:");
                let r3 = ui.add_enabled(
                    !is_running,
                    TextEdit::singleline(&mut self.cfg.server_name).desired_width(160.0),
                );
                if r1.changed() || r3.changed() {
                    self.save_cfg_silent();
                }

                if let Some(ip) = detect_lan_ip() {
                    let ip_s = ip.to_string();
                    if self.cfg.server_bind_ip != ip_s && !is_running {
                        if ui.button(format!("LAN-IP ({ip_s})")).clicked() {
                            self.cfg.server_bind_ip = ip_s;
                            self.save_cfg_silent();
                        }
                    }
                }
            });

            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if !is_running {
                    if ui
                        .add(
                            theme::primary_button("   LAN-Server starten (ohne Login)   ")
                                .min_size(Vec2::new(280.0, 40.0)),
                        )
                        .clicked()
                    {
                        self.save_cfg_silent();
                        match self.server.start(&self.cfg) {
                            Ok(()) => {
                                self.cfg.server_addr =
                                    format!("{}:{}", self.cfg.server_bind_ip.trim(), self.cfg.server_port);
                                self.save_cfg_silent();
                                self.set_ok("LAN-Server gestartet (nach ca. 5-10 s bereit).");
                            }
                            Err(e) => self.set_err(e),
                        }
                    }
                } else if ui
                    .add(
                        theme::danger_button("   Server sauber beenden (/quit)   ")
                            .min_size(Vec2::new(260.0, 40.0)),
                    )
                    .clicked()
                {
                    self.server.stop_graceful();
                    self.set_ok("Server speichert und wird beendet...");
                }

                if ui.button("Datenbank-Ordner öffnen").clicked() {
                    let db_dir = if self.cfg.openhl_home.trim().is_empty() {
                        dirs::data_local_dir()
                            .map(|d| d.join("OpenHL").join("server").to_string_lossy().into_owned())
                            .unwrap_or_default()
                    } else {
                        format!("{}/server", self.cfg.openhl_home.trim())
                    };
                    runner::open_folder_in_file_manager(&db_dir);
                }
            });
        });

        ui.add_space(8.0);

        // Schnellbefehle (nur sinnvoll, wenn Server existiert)
        if server_exists {
            theme::card_frame().show(ui, |ui| {
                ui.label(RichText::new("Schnellbefehle & Konsole").strong().color(theme::GOLD_TEXT));
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    for (label, cmd) in [
                        ("Spieler (/list)", "/list"),
                        ("Speichern (/save)", "/save"),
                        ("Backup (/backup)", "/backup"),
                        ("Morgen (09:00)", "/time 09:00"),
                        ("Mittag (13:00)", "/time 13:00"),
                        ("Nacht (22:00)", "/time 22:00"),
                        ("Klar", "/weather clear"),
                        ("Schnee", "/weather snow"),
                        ("Regen", "/weather lightrain"),
                        ("Winter", "/season winter"),
                        ("Sommer", "/season summer"),
                    ] {
                        if ui.add_enabled(is_running, egui::Button::new(label)).clicked() {
                            if let Err(e) = self.server.send_command(cmd) {
                                self.set_err(e);
                            }
                        }
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let resp = ui.add_enabled(
                        is_running,
                        TextEdit::singleline(&mut self.console_input)
                            .desired_width(ui.available_width() - 105.0)
                            .hint_text("Konsolenbefehl, z. B. /tp Name1 Name2 oder /say Hallo!"),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (enter || ui.add_enabled(is_running, egui::Button::new("Senden")).clicked())
                        && !self.console_input.trim().is_empty()
                    {
                        let cmd = std::mem::take(&mut self.console_input);
                        if let Err(e) = self.server.send_command(&cmd) {
                            self.set_err(e);
                        }
                    }
                });
            });

            ui.add_space(8.0);

            // Live-Server-Log
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Server-Log").strong().color(theme::GOLD_TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.checkbox(&mut self.auto_scroll_server, "Auto-Scroll");
                        if ui.button("Leeren").clicked() {
                            self.server.shared.lock().unwrap().logs.clear();
                        }
                    });
                });
                ui.add_space(4.0);
                let logs: Vec<String> = self.server.shared.lock().unwrap().logs.iter().cloned().collect();
                ScrollArea::vertical()
                    .id_salt("server_log_scroll")
                    .max_height(ui.available_height().max(150.0))
                    .stick_to_bottom(self.auto_scroll_server)
                    .show(ui, |ui| {
                        for line in &logs {
                            ui.label(RichText::new(line).monospace().size(12.0));
                        }
                    });
            });
        }
    }

    fn ui_settings_tab(&mut self, ui: &mut egui::Ui) {
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pfade & Speicherorte").strong().size(16.0).color(theme::GOLD_TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Speichern").clicked() {
                        match self.cfg.save() {
                            Ok(()) => self.set_ok("Einstellungen gespeichert."),
                            Err(e) => self.set_err(e),
                        }
                    }
                    if ui.button("Automatisch erkennen").clicked() {
                        self.cfg.auto_detect_all();
                        let _ = self.cfg.save();
                        self.set_ok("Pfade automatisch gesucht und übernommen.");
                    }
                });
            });
            ui.add_space(8.0);

            egui::Grid::new("settings_grid")
                .num_columns(3)
                .spacing([10.0, 8.0])
                .min_col_width(140.0)
                .show(ui, |ui| {
                    ui.label("OpenHL-Client:");
                    ui.add(TextEdit::singleline(&mut self.cfg.client_exe).desired_width(480.0));
                    path_status_badge(ui, Path::new(self.cfg.client_exe.trim()).is_file());
                    ui.end_row();

                    ui.label("OpenHL-Server (optional):");
                    ui.add(TextEdit::singleline(&mut self.cfg.server_exe).desired_width(480.0));
                    path_status_badge(ui, Path::new(self.cfg.server_exe.trim()).is_file());
                    ui.end_row();

                    ui.label("Hogwarts Legacy Ordner:");
                    ui.add(
                        TextEdit::singleline(&mut self.cfg.game_dir)
                            .desired_width(480.0)
                            .hint_text("(leer = OpenHL sucht Steam/Epic automatisch)"),
                    );
                    if self.cfg.game_dir.trim().is_empty() {
                        ui.label(RichText::new("Auto").color(theme::TEXT_MUTED));
                    } else {
                        path_status_badge(ui, Path::new(self.cfg.game_dir.trim()).is_dir());
                    }
                    ui.end_row();

                    ui.label("OPENHL_HOME (Daten/Cache):");
                    ui.add(
                        TextEdit::singleline(&mut self.cfg.openhl_home)
                            .desired_width(480.0)
                            .hint_text("(leer = System-Standard)"),
                    );
                    if self.cfg.openhl_home.trim().is_empty() {
                        ui.label(RichText::new("Standard").color(theme::TEXT_MUTED));
                    } else {
                        path_status_badge(ui, Path::new(self.cfg.openhl_home.trim()).is_dir());
                    }
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Konfigurationsdatei: {}", AppConfig::config_path().display()))
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        });

        ui.add_space(10.0);

        // Client / Prepare / Doctor Log
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Client- / Prepare- / Doctor-Log").strong().color(theme::GOLD_TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.checkbox(&mut self.auto_scroll_client, "Auto-Scroll");
                    if ui.button("Leeren").clicked() {
                        self.client.shared.lock().unwrap().logs.clear();
                    }
                });
            });
            ui.add_space(4.0);
            let logs: Vec<String> = self.client.shared.lock().unwrap().logs.iter().cloned().collect();
            ScrollArea::vertical()
                .id_salt("client_log_scroll")
                .max_height(ui.available_height().max(180.0))
                .stick_to_bottom(self.auto_scroll_client)
                .show(ui, |ui| {
                    if logs.is_empty() {
                        ui.label(
                            RichText::new("Noch keine Ausgabe. Starte Spiel, Cache-Vorbereitung oder System-Check.")
                                .color(theme::TEXT_MUTED),
                        );
                    } else {
                        for line in &logs {
                            ui.label(RichText::new(line).monospace().size(12.0));
                        }
                    }
                });
        });
    }
}

fn paint_status_dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.5, color);
}

fn path_status_badge(ui: &mut egui::Ui, ok: bool) {
    if ok {
        ui.label(RichText::new("OK").strong().color(theme::GREEN));
    } else {
        ui.label(RichText::new("Fehlt").strong().color(theme::AMBER));
    }
}

impl eframe::App for OpenHlLanApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.server.poll_exit();
        self.client.poll_exit();
        self.probe.maybe_refresh(&self.cfg.server_addr, false);

        // Regelmäßig aktualisieren für Live-Logs und Server-Ping
        ctx.request_repaint_after(Duration::from_millis(350));

        egui::TopBottomPanel::bottom("toast_bar")
            .frame(egui::Frame::new().fill(theme::BG_PANEL).inner_margin(egui::Margin::symmetric(16, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((msg, is_err)) = &self.toast {
                        let color = if *is_err { theme::RED } else { theme::GREEN };
                        ui.label(RichText::new(msg).color(color).size(13.0));
                    } else {
                        ui.label(
                            RichText::new("100 % lokales LAN · Kein openhl.app / Kein Coinbase erforderlich")
                                .color(theme::TEXT_MUTED)
                                .size(12.5),
                        );
                    }
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.ui_header(ui);
            match self.tab {
                Tab::Play => self.ui_play_tab(ui),
                Tab::Server => self.ui_server_tab(ui),
                Tab::Settings => self.ui_settings_tab(ui),
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.cfg.save();
        self.server.stop_and_wait_on_exit();
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OpenHL LAN-Launcher")
            .with_inner_size([920.0, 670.0])
            .with_min_inner_size([760.0, 540.0]),
        ..Default::default()
    };

    eframe::run_native(
        "OpenHL LAN-Launcher",
        options,
        Box::new(|cc| Ok(Box::new(OpenHlLanApp::new(cc)))),
    )
}
