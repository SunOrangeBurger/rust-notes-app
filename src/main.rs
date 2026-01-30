#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use egui_dock::{DockArea, DockState, Style, TabViewer};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};
use std::fs;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0]),
        ..Default::default()
    };
    
    eframe::run_native(
        "ArcVyn Studio",
        options,
        Box::new(|cc| {
            setup_custom_theme(&cc.egui_ctx);
            let app = NotepadApp::load_session().unwrap_or_else(NotepadApp::new);
            Ok(Box::new(app))
        }),
    )
}

fn setup_custom_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(46, 52, 64);
    visuals.window_fill = egui::Color32::from_rgb(59, 66, 82);
    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(46, 52, 64);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(136, 192, 208);
    visuals.selection.bg_fill = egui::Color32::from_rgba_premultiplied(136, 192, 208, 40);
    ctx.set_visuals(visuals);
}

struct Document {
    title: String,
    path: Option<PathBuf>,
    content: String,
    is_dirty: bool,
    language: String,
    undo_stack: Vec<String>,
    redo_stack: Vec<String>,
    last_edit_time: f64,
    version_history: Vec<VersionSnapshot>,
    last_version_save: f64,
}

#[derive(Clone)]
struct VersionSnapshot {
    content: String,
    #[allow(dead_code)]
    timestamp: u64,
    label: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct SessionDocument {
    title: String,
    path: Option<PathBuf>,
    content: String,
    language: String,
}

struct MyTabViewer;

impl TabViewer for MyTabViewer {
    type Tab = Document;

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        let mut title = tab.title.clone();
        if tab.is_dirty { title.push('*'); }
        if !tab.version_history.is_empty() {
            title.push_str(&format!(" [{}]", tab.version_history.len()));
        }
        title.into()
    }
    
    fn context_menu(&mut self, _ui: &mut egui::Ui, _tab: &mut Self::Tab, _surface: egui_dock::SurfaceIndex, _node: egui_dock::NodeIndex) {
        // Context menu is handled in the main app
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        let theme = egui_extras::syntax_highlighting::CodeTheme::from_memory(ui.ctx(), ui.style());
        
        let layouter = |ui: &egui::Ui, string: &str, wrap_width: f32| -> Arc<egui::Galley> {
            let mut layout_job = egui_extras::syntax_highlighting::highlight(
                ui.ctx(),
                ui.style(),
                &theme,
                string,
                &tab.language,
            );
            layout_job.wrap.max_width = wrap_width;
            ui.fonts(|f| f.layout_job(layout_job))
        };

        ui.vertical(|ui| {
            // Status bar at top
            ui.horizontal(|ui| {
                ui.label(format!("Lines: {} | Chars: {} | Lang: {}", 
                    tab.content.lines().count(), 
                    tab.content.len(),
                    tab.language.to_uppercase()
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(path) = &tab.path {
                        ui.label(format!("📁 {}", path.display()));
                    }
                });
            });
            ui.separator();
            
            ui.add_space(2.0);
            egui::ScrollArea::vertical()
                .id_salt(&tab.title)
                .show(ui, |ui| {
                    let old_content = tab.content.clone();
                    let res = ui.add(
                        egui::TextEdit::multiline(&mut tab.content)
                            .font(egui::TextStyle::Monospace)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .layouter(&mut |ui, text, wrap| layouter(ui, text, wrap)),
                    );
                    
                    if res.changed() {
                        tab.is_dirty = true;
                        let current_time = ui.ctx().input(|i| i.time);
                        
                        // Undo stack management
                        if current_time - tab.last_edit_time > 0.5 {
                            tab.undo_stack.push(old_content);
                            if tab.undo_stack.len() > 50 {
                                tab.undo_stack.remove(0);
                            }
                            tab.redo_stack.clear();
                        }
                        tab.last_edit_time = current_time;
                    }
                    
                    // Keyboard shortcuts
                    if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
                        if let Some(prev) = tab.undo_stack.pop() {
                            tab.redo_stack.push(tab.content.clone());
                            tab.content = prev;
                            tab.is_dirty = true;
                        }
                    }
                    if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y)) {
                        if let Some(next) = tab.redo_stack.pop() {
                            tab.undo_stack.push(tab.content.clone());
                            tab.content = next;
                            tab.is_dirty = true;
                        }
                    }
                });
        });
    }

    fn on_close(&mut self, tab: &mut Self::Tab) -> bool {
        // If there are unsaved changes, we could show a dialog here
        // For now, just allow closing
        if tab.is_dirty {
            // In a real app, you'd show a confirmation dialog
            // For now, we'll just allow it
        }
        true 
    }
    
    fn clear_background(&self, _tab: &Self::Tab) -> bool {
        true
    }
}

struct NotepadApp {
    dock_state: DockState<Document>,
    project_root: Option<PathBuf>,
    sidebar_visible: bool,
    auto_save: bool,
    last_save: f64,
    search_query: String,
    search_results: Vec<(String, PathBuf)>,
    show_search: bool,
    recent_files: Vec<PathBuf>,
    font_size: f32,
    word_wrap: bool,
    show_line_numbers: bool,
    theme_mode: ThemeMode,
    show_version_history: bool,
    renaming_file: Option<PathBuf>,
    rename_buffer: String,
}

#[derive(PartialEq, Clone, Copy)]
enum ThemeMode {
    Dark,
    Light,
    Nord,
}

impl NotepadApp {
    fn new() -> Self {
        let welcome = Document {
            title: "Welcome".to_string(),
            path: None,
            content: "# ArcVyn Studio\n\n## Features:\n- 📝 Syntax highlighting for multiple languages\n- 💾 Auto-save every 5 seconds\n- � Version history (auto-save every 10 mins)\n- �🔍 Project-wide search (Ctrl+Shift+F)\n- ↩️  Undo/Redo (Ctrl+Z/Y)\n- 🎨 Multiple themes\n- 📁 File explorer with tree view\n- ✏️  Rename files in explorer (F2)\n- 📊 Line/character count\n- 🔖 Recent files\n- ⚡ Smooth animations\n- 📑 Multiple tabs with dock system\n\n## Shortcuts:\n- Ctrl+O: Open file\n- Ctrl+S: Save\n- Ctrl+N: New file\n- Ctrl+W: Close tab\n- Ctrl+Shift+F: Search in project\n- Ctrl+Z: Undo\n- Ctrl+Y: Redo\n- F2: Rename file in explorer\n- Right-click tab: Save version manually".to_string(),
            is_dirty: false,
            language: "md".to_string(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_edit_time: 0.0,
            version_history: Vec::new(),
            last_version_save: 0.0,
        };
        Self {
            dock_state: DockState::new(vec![welcome]),
            project_root: None,
            sidebar_visible: true,
            auto_save: true,
            last_save: 0.0,
            search_query: String::new(),
            search_results: Vec::new(),
            show_search: false,
            recent_files: Vec::new(),
            font_size: 14.0,
            word_wrap: true,
            show_line_numbers: true,
            theme_mode: ThemeMode::Dark,
            show_version_history: false,
            renaming_file: None,
            rename_buffer: String::new(),
        }
    }

    fn open_file(&mut self, path: PathBuf) {
        if let Ok(content) = std::fs::read_to_string(&path) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("txt").to_string();
            let doc = Document { 
                title: name, 
                path: Some(path.clone()), 
                content, 
                is_dirty: false, 
                language: ext,
                undo_stack: Vec::new(),
                redo_stack: Vec::new(),
                last_edit_time: 0.0,
                version_history: Vec::new(),
                last_version_save: 0.0,
            };
            self.dock_state.main_surface_mut().push_to_focused_leaf(doc);
            
            // Add to recent files
            if !self.recent_files.contains(&path) {
                self.recent_files.insert(0, path);
                if self.recent_files.len() > 10 {
                    self.recent_files.pop();
                }
            }
        }
    }
    
    fn close_current_tab(&mut self) {
        // Get all tab indices
        let tabs: Vec<_> = self.dock_state.iter_all_tabs().map(|(a, _)| a).collect();
        
        if let Some(&(surface_idx, node_idx)) = tabs.first() {
            // Remove the first tab (which should be the focused one)
            self.dock_state.remove_tab((surface_idx, node_idx, egui_dock::TabIndex(0)));
            
            // If no tabs left, create a new welcome tab
            if self.dock_state.iter_all_tabs().count() == 0 {
                self.new_file();
            }
        }
    }
    
    fn new_file(&mut self) {
        let count = self.dock_state.iter_all_tabs().count();
        let doc = Document {
            title: format!("Untitled-{}", count + 1),
            path: None,
            content: String::new(),
            is_dirty: false,
            language: "txt".to_string(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_edit_time: 0.0,
            version_history: Vec::new(),
            last_version_save: 0.0,
        };
        self.dock_state.main_surface_mut().push_to_focused_leaf(doc);
    }
    
    fn save_version_snapshot(&mut self, manual: bool) {
        if let Some((_, tab)) = self.dock_state.find_active_focused() {
            let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
            let label = if manual {
                format!("Manual save - {}", chrono_format(timestamp))
            } else {
                format!("Auto-save - {}", chrono_format(timestamp))
            };
            
            let snapshot = VersionSnapshot {
                content: tab.content.clone(),
                timestamp,
                label,
            };
            tab.version_history.push(snapshot);
            tab.last_version_save = timestamp as f64;
            
            // Keep only last 50 versions
            if tab.version_history.len() > 50 {
                tab.version_history.remove(0);
            }
        }
    }
    
    fn restore_version(&mut self, index: usize) {
        if let Some((_, tab)) = self.dock_state.find_active_focused() {
            if index < tab.version_history.len() {
                tab.content = tab.version_history[index].content.clone();
                tab.is_dirty = true;
            }
        }
    }
    
    fn save_current_file(&mut self) {
        if let Some((_, tab)) = self.dock_state.find_active_focused() {
            if let Some(path) = &tab.path {
                let _ = std::fs::write(path, &tab.content);
                tab.is_dirty = false;
            } else {
                // Save as dialog
                if let Some(path) = rfd::FileDialog::new().save_file() {
                    let _ = std::fs::write(&path, &tab.content);
                    tab.path = Some(path.clone());
                    tab.title = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    tab.is_dirty = false;
                }
            }
        }
    }
    
    fn search_in_project(&mut self) {
        self.search_results.clear();
        if let Some(root) = &self.project_root {
            if !self.search_query.is_empty() {
                self.recursive_search(root.clone());
            }
        }
    }
    
    fn recursive_search(&mut self, path: PathBuf) {
        if let Ok(entries) = std::fs::read_dir(&path) {
            for entry in entries.filter_map(|e| e.ok()) {
                let file_path = entry.path();
                if file_path.is_dir() {
                    self.recursive_search(file_path);
                } else if let Ok(content) = std::fs::read_to_string(&file_path) {
                    if content.to_lowercase().contains(&self.search_query.to_lowercase()) {
                        let name = file_path.file_name().unwrap_or_default().to_string_lossy().to_string();
                        self.search_results.push((name, file_path));
                    }
                }
            }
        }
    }
    
fn apply_theme(&self, ctx: &egui::Context) {
    let visuals = match self.theme_mode {
        ThemeMode::Dark => {
            let mut v = egui::Visuals::dark();

            v.panel_fill = egui::Color32::from_rgb(24, 24, 27);
            v.window_fill = egui::Color32::from_rgb(39, 39, 42);

            v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(24, 24, 27);
            v.widgets.inactive.bg_fill = egui::Color32::from_rgb(51, 51, 56);
            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(82, 82, 91);
            v.widgets.active.bg_fill = egui::Color32::from_rgb(99, 102, 241);

            v.selection.bg_fill = egui::Color32::from_rgba_premultiplied(99, 102, 241, 80);
            v.selection.stroke.color = egui::Color32::from_rgb(129, 140, 248);

            v
        }

        ThemeMode::Light => {
            let mut v = egui::Visuals::light();

            v.panel_fill = egui::Color32::from_rgb(241, 245, 249);
            v.window_fill = egui::Color32::from_rgb(255, 255, 255);

            v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(241, 245, 249);
            v.widgets.inactive.bg_fill = egui::Color32::from_rgb(226, 232, 240);
            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(203, 213, 225);
            v.widgets.active.bg_fill = egui::Color32::from_rgb(59, 130, 246);

            v.selection.bg_fill = egui::Color32::from_rgba_premultiplied(59, 130, 246, 70);
            v.selection.stroke.color = egui::Color32::from_rgb(37, 99, 235);

            v
        }

        ThemeMode::Nord => {
            let mut v = egui::Visuals::dark();

            v.panel_fill = egui::Color32::from_rgb(36, 41, 53);
            v.window_fill = egui::Color32::from_rgb(46, 52, 64);

            v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(36, 41, 53);
            v.widgets.inactive.bg_fill = egui::Color32::from_rgb(59, 66, 82);
            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(76, 86, 106);
            v.widgets.active.bg_fill = egui::Color32::from_rgb(136, 192, 208);

            v.selection.bg_fill =
                egui::Color32::from_rgba_premultiplied(136, 192, 208, 90);
            v.selection.stroke.color = egui::Color32::from_rgb(143, 188, 187);

            v
        }
    };

    ctx.set_visuals(visuals);
}

    fn load_session() -> Option<Self> {
        let config_dir = directories::ProjectDirs::from("", "", "ArcVyn Studio")?
            .config_dir()
            .to_path_buf();
        let session_file = config_dir.join("session.json");

        if !session_file.exists() {
            return None;
        }

        let content = fs::read_to_string(&session_file).ok()?;
        let state: SessionState = serde_json::from_str(&content).ok()?;

        // Reconstruct documents from session
        let mut documents = Vec::new();
        for doc in state.open_files {
            if let Some(path) = &doc.path {
                if path.exists() {
                    if let Ok(content) = fs::read_to_string(path) {
                        documents.push(Document {
                            title: doc.title,
                            path: Some(path.clone()),
                            content,
                            is_dirty: false,
                            language: doc.language,
                            undo_stack: Vec::new(),
                            redo_stack: Vec::new(),
                            last_edit_time: 0.0,
                            version_history: Vec::new(),
                            last_version_save: 0.0,
                        });
                    }
                }
            } else {
                // Unsaved document
                documents.push(Document {
                    title: doc.title,
                    path: None,
                    content: doc.content,
                    is_dirty: false,
                    language: doc.language,
                    undo_stack: Vec::new(),
                    redo_stack: Vec::new(),
                    last_edit_time: 0.0,
                    version_history: Vec::new(),
                    last_version_save: 0.0,
                });
            }
        }

        // If no documents loaded, create welcome tab
        if documents.is_empty() {
            return None;
        }

        let theme_mode = match state.theme_mode {
            1 => ThemeMode::Light,
            2 => ThemeMode::Nord,
            _ => ThemeMode::Dark,
        };

        Some(Self {
            dock_state: DockState::new(documents),
            project_root: state.project_root,
            sidebar_visible: state.sidebar_visible,
            auto_save: true,
            last_save: 0.0,
            search_query: String::new(),
            search_results: Vec::new(),
            show_search: false,
            recent_files: state.recent_files,
            font_size: state.font_size,
            word_wrap: true,
            show_line_numbers: true,
            theme_mode,
            show_version_history: false,
            renaming_file: None,
            rename_buffer: String::new(),
        })
    }

    fn save_session(&self) {
        let config_dir = match directories::ProjectDirs::from("", "", "ArcVyn Studio") {
            Some(dirs) => dirs.config_dir().to_path_buf(),
            None => return,
        };

        // Create config directory if it doesn't exist
        let _ = fs::create_dir_all(&config_dir);

        let open_files: Vec<SessionDocument> = self
            .dock_state
            .iter_all_tabs()
            .map(|(_, doc)| SessionDocument {
                title: doc.title.clone(),
                path: doc.path.clone(),
                content: doc.content.clone(),
                language: doc.language.clone(),
            })
            .collect();

        let theme_mode = match self.theme_mode {
            ThemeMode::Light => 1,
            ThemeMode::Nord => 2,
            ThemeMode::Dark => 0,
        };

        let state = SessionState {
            open_files,
            project_root: self.project_root.clone(),
            recent_files: self.recent_files.clone(),
            theme_mode,
            font_size: self.font_size,
            sidebar_visible: self.sidebar_visible,
        };

        let session_file = config_dir.join("session.json");
        if let Ok(json) = serde_json::to_string_pretty(&state) {
            let _ = fs::write(session_file, json);
        }
    }
}

fn chrono_format(timestamp: u64) -> String {
    let dt = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(timestamp);
    let now = SystemTime::now();
    let elapsed = now.duration_since(dt).unwrap_or_default().as_secs();
    
    if elapsed < 60 {
        format!("{}s ago", elapsed)
    } else if elapsed < 3600 {
        format!("{}m ago", elapsed / 60)
    } else if elapsed < 86400 {
        format!("{}h ago", elapsed / 3600)
    } else {
        format!("{}d ago", elapsed / 86400)
    }
}

fn render_tree(ui: &mut egui::Ui, path: PathBuf, app: &mut NotepadApp) {
    if let Ok(entries) = std::fs::read_dir(&path) {
        let mut entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
        entries.sort_by_key(|e| (e.file_type().map(|t| !t.is_dir()).unwrap_or(true), e.file_name()));

        for entry in entries {
            let file_path = entry.path();
            let file_name = entry.file_name().to_string_lossy().to_string();

            if file_path.is_dir() {
                egui::CollapsingHeader::new(format!("📁 {}", file_name))
                    .show(ui, |ui| render_tree(ui, file_path, app));
            } else {
                // Check if this file is being renamed
                let is_renaming = app.renaming_file.as_ref() == Some(&file_path);
                
                if is_renaming {
                    ui.horizontal(|ui| {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut app.rename_buffer)
                                .desired_width(150.0)
                        );
                        
                        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            // Perform rename
                            if !app.rename_buffer.is_empty() {
                                let new_path = file_path.parent().unwrap().join(&app.rename_buffer);
                                if std::fs::rename(&file_path, &new_path).is_ok() {
                                    // Update any open tabs with this file
                                    for (_, tab) in app.dock_state.iter_all_tabs_mut() {
                                        if tab.path.as_ref() == Some(&file_path) {
                                            tab.path = Some(new_path.clone());
                                            tab.title = app.rename_buffer.clone();
                                        }
                                    }
                                }
                            }
                            app.renaming_file = None;
                        }
                        
                        if ui.button("✓").clicked() {
                            if !app.rename_buffer.is_empty() {
                                let new_path = file_path.parent().unwrap().join(&app.rename_buffer);
                                if std::fs::rename(&file_path, &new_path).is_ok() {
                                    for (_, tab) in app.dock_state.iter_all_tabs_mut() {
                                        if tab.path.as_ref() == Some(&file_path) {
                                            tab.path = Some(new_path.clone());
                                            tab.title = app.rename_buffer.clone();
                                        }
                                    }
                                }
                            }
                            app.renaming_file = None;
                        }
                        
                        if ui.button("✖").clicked() {
                            app.renaming_file = None;
                        }
                    });
                } else {
                    let response = ui.selectable_label(false, format!("📄 {}", file_name));
                    
                    if response.clicked() {
                        app.open_file(file_path.clone());
                    }
                    
                    response.context_menu(|ui| {
                        if ui.button("✏️ Rename (F2)").clicked() {
                            app.renaming_file = Some(file_path.clone());
                            app.rename_buffer = file_name.clone();
                            ui.close_menu();
                        }
                        if ui.button("🗑️ Delete").clicked() {
                            let _ = std::fs::remove_file(&file_path);
                            ui.close_menu();
                        }
                    });
                    
                    // F2 to rename when hovering
                    if response.hovered() && ui.input(|i| i.key_pressed(egui::Key::F2)) {
                        app.renaming_file = Some(file_path.clone());
                        app.rename_buffer = file_name.clone();
                    }
                }
            }
        }
    }
}

impl eframe::App for NotepadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply theme
        self.apply_theme(ctx);
        
        // Animation logic: 0.2s slide
        let sidebar_anim = ctx.animate_bool_with_time(egui::Id::new("sidebar_anim"), self.sidebar_visible, 0.2);
        let search_anim = ctx.animate_bool_with_time(egui::Id::new("search_anim"), self.show_search, 0.15);

        // Keyboard shortcuts
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::O)) {
            if let Some(path) = rfd::FileDialog::new().pick_file() {
                self.open_file(path);
            }
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_current_file();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::N)) {
            self.new_file();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::W)) {
            self.close_current_tab();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::F)) {
            self.show_search = !self.show_search;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::H)) {
            self.show_version_history = !self.show_version_history;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::S)) {
            self.save_version_snapshot(true);
        }

        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                if ui.button(if self.sidebar_visible { "⏴" } else { "⏵" }).clicked() {
                    self.sidebar_visible = !self.sidebar_visible;
                }
                ui.separator();
                
                ui.menu_button("File", |ui| {
                    if ui.button("📄 New (Ctrl+N)").clicked() {
                        self.new_file();
                        ui.close_menu();
                    }
                    if ui.button("📂 Open File (Ctrl+O)").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            self.open_file(path);
                        }
                        ui.close_menu();
                    }
                    if ui.button("📁 Open Folder...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() { 
                            self.project_root = Some(path); 
                        }
                        ui.close_menu();
                    }
                    if ui.button("💾 Save (Ctrl+S)").clicked() {
                        self.save_current_file();
                        ui.close_menu();
                    }
                    if ui.button("💾 Save Version (Ctrl+Shift+S)").clicked() {
                        self.save_version_snapshot(true);
                        ui.close_menu();
                    }
                    if ui.button("❌ Close Tab (Ctrl+W)").clicked() {
                        self.close_current_tab();
                        ui.close_menu();
                    }
                    ui.separator();
                    if !self.recent_files.is_empty() {
                        ui.menu_button("🕒 Recent Files", |ui| {
                            for path in self.recent_files.clone() {
                                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                                if ui.button(&name).clicked() {
                                    self.open_file(path);
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
                
                ui.menu_button("Edit", |ui| {
                    if ui.button("🔍 Find in Project (Ctrl+Shift+F)").clicked() {
                        self.show_search = !self.show_search;
                        ui.close_menu();
                    }
                });
                
                ui.menu_button("View", |ui| {
                    ui.menu_button("🎨 Theme", |ui| {
                        if ui.selectable_label(self.theme_mode == ThemeMode::Dark, "Dark").clicked() {
                            self.theme_mode = ThemeMode::Dark;
                        }
                        if ui.selectable_label(self.theme_mode == ThemeMode::Light, "Light").clicked() {
                            self.theme_mode = ThemeMode::Light;
                        }
                        if ui.selectable_label(self.theme_mode == ThemeMode::Nord, "Nord").clicked() {
                            self.theme_mode = ThemeMode::Nord;
                        }
                    });
                    ui.separator();
                    ui.checkbox(&mut self.word_wrap, "Word Wrap");
                    ui.checkbox(&mut self.show_line_numbers, "Line Numbers");
                    ui.separator();
                    if ui.button("🕒 Version History (Ctrl+Shift+H)").clicked() {
                        self.show_version_history = !self.show_version_history;
                        ui.close_menu();
                    }
                });
                
                ui.menu_button("Settings", |ui| {
                    ui.checkbox(&mut self.auto_save, "Auto-save (5s)");
                    ui.separator();
                    ui.label("Font Size:");
                    ui.add(egui::Slider::new(&mut self.font_size, 8.0..=24.0));
                });
                
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label("ArcVyn Studio");
                });
            });
        });

        // Search panel
        if search_anim > 0.001 {
            egui::TopBottomPanel::top("search_panel")
                .exact_height(120.0 * search_anim)
                .show(ctx, |ui| {
                    ui.set_opacity(search_anim);
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.heading("🔍 Search in Project");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✖").clicked() {
                                self.show_search = false;
                            }
                        });
                    });
                    ui.separator();
                    
                    ui.horizontal(|ui| {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .hint_text("Enter search term...")
                                .desired_width(300.0)
                        );
                        if ui.button("Search").clicked() || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                            self.search_in_project();
                        }
                        ui.label(format!("Found: {} files", self.search_results.len()));
                    });
                    
                    egui::ScrollArea::vertical().max_height(60.0).show(ui, |ui| {
                        for (name, path) in self.search_results.clone() {
                            if ui.selectable_label(false, format!("📄 {}", name)).clicked() {
                                self.open_file(path);
                            }
                        }
                    });
                });
        }
        
        // Sidebar Animation & Opacity
        if sidebar_anim > 0.001 {
            egui::SidePanel::left("sidebar")
                .resizable(false)
                .exact_width(220.0 * sidebar_anim)
                .show(ctx, |ui| {
                    ui.set_opacity(sidebar_anim);
                    ui.add_space(5.0);
                    ui.heading("📁 Explorer");
                    ui.separator();
                    if let Some(root) = self.project_root.clone() {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            render_tree(ui, root, self);
                        });
                    } else {
                        ui.label("No folder opened");
                        if ui.button("Open Folder...").clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                self.project_root = Some(path);
                            }
                        }
                    }
                });
        }

        let mut viewer = MyTabViewer;
        DockArea::new(&mut self.dock_state)
            .style(Style::from_egui(ctx.style().as_ref()))
            .show(ctx, &mut viewer);

        // Auto-save files every 5 seconds
        if self.auto_save && ctx.input(|i| i.time) - self.last_save > 5.0 {
            for (_, tab) in self.dock_state.iter_all_tabs_mut() {
                if tab.is_dirty && tab.path.is_some() {
                    let _ = std::fs::write(tab.path.as_ref().unwrap(), &tab.content);
                    tab.is_dirty = false;
                }
            }
            self.last_save = ctx.input(|i| i.time);
        }
        
        // Auto-save version snapshots every 10 minutes (600 seconds)
        let current_time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as f64;
        for (_, tab) in self.dock_state.iter_all_tabs_mut() {
            if current_time - tab.last_version_save > 600.0 && !tab.content.is_empty() {
                let timestamp = current_time as u64;
                let snapshot = VersionSnapshot {
                    content: tab.content.clone(),
                    timestamp,
                    label: format!("Auto-save - {}", chrono_format(timestamp)),
                };
                tab.version_history.push(snapshot);
                tab.last_version_save = current_time;
                
                // Keep only last 50 versions
                if tab.version_history.len() > 50 {
                    tab.version_history.remove(0);
                }
            }
        }

        // Version History Panel
        if self.show_version_history {
            egui::SidePanel::right("version_history")
                .resizable(true)
                .default_width(300.0)
                .show(ctx, |ui| {
                    ui.heading("🕒 Version History");
                    ui.separator();
                    
                    // Clone the data we need to avoid borrow issues
                    let active_tab_info = self.dock_state.find_active_focused()
                        .map(|(_, tab)| (tab.title.clone(), tab.version_history.clone()));
                    
                    if let Some((title, versions)) = active_tab_info {
                        ui.label(format!("File: {}", title));
                        ui.label(format!("Versions: {}", versions.len()));
                        ui.separator();
                        
                        if ui.button("💾 Save Current Version").clicked() {
                            self.save_version_snapshot(true);
                        }
                        
                        ui.add_space(10.0);
                        
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for (i, version) in versions.iter().enumerate().rev() {
                                ui.group(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(format!("#{}", i + 1));
                                        ui.separator();
                                        ui.label(&version.label);
                                    });
                                    ui.label(format!("Size: {} chars", version.content.len()));
                                    
                                    if ui.button("↩️ Restore").clicked() {
                                        self.restore_version(i);
                                    }
                                });
                                ui.add_space(5.0);
                            }
                        });
                    } else {
                        ui.label("No active tab");
                    }
                });
        }
        
        // Bottom status bar
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let tab_count = self.dock_state.iter_all_tabs().count();
                ui.label(format!("📑 {} tabs open", tab_count));
                ui.separator();
                
                if let Some((_, tab)) = self.dock_state.find_active_focused() {
                    ui.label(format!("📝 {} lines", tab.content.lines().count()));
                    ui.separator();
                    ui.label(format!("🔤 {} chars", tab.content.len()));
                    ui.separator();
                    ui.label(format!("🕒 {} versions", tab.version_history.len()));
                    if tab.is_dirty {
                        ui.separator();
                        ui.label("● Modified");
                    }
                }
                
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.auto_save {
                        ui.label("💾 Auto-save ON");
                    }
                });
            });
        });
        
        if sidebar_anim > 0.0 && sidebar_anim < 1.0 {
            ctx.request_repaint();
        }
        if search_anim > 0.0 && search_anim < 1.0 {
            ctx.request_repaint();
        }
    }
}

