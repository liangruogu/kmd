use kmd_core::ir::{BlockElement, InlineElement, KmdDocument};
use ratatui_image::picker::Picker;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use walkdir::WalkDir;

#[derive(Clone, PartialEq)]
pub enum AppMode {
    Viewer,
    FilePicker,
}

#[derive(Clone)]
pub enum ImageState {
    Loaded(ratatui_image::protocol::Protocol, u32, u32),
    Failed,
}

pub struct App {
    pub document: KmdDocument,
    pub scroll: u16,
    pub exit: bool,
    pub picker: Option<Picker>,
    pub images: Arc<Mutex<HashMap<String, ImageState>>>,
    pub link_regions: Arc<Mutex<Vec<(ratatui::layout::Rect, String)>>>,
    pub tick: u64,
    pub content_height: u16,
    pub viewport_height: u16,

    // File Picker State
    pub mode: AppMode,
    pub file_list: Vec<PathBuf>,
    pub filtered_list: Vec<PathBuf>,
    pub search_query: String,
    pub selected_file_idx: usize,
    pub base_path: Option<PathBuf>,
    pub input_mode: bool,
}

impl App {
    pub fn new(document: KmdDocument, base_path: Option<PathBuf>) -> Self {
        // Initialize Picker with fallback
        let picker = match Picker::from_query_stdio() {
            Ok(p) => Some(p),
            Err(_) => Some(Picker::halfblocks()),
        };

        let images = Arc::new(Mutex::new(HashMap::new()));
        let link_regions = Arc::new(Mutex::new(Vec::new()));

        let mut app = Self {
            document,
            scroll: 0,
            exit: false,
            picker,
            images,
            link_regions,
            tick: 0,
            content_height: 0,
            viewport_height: 0,
            mode: AppMode::Viewer,
            file_list: Vec::new(),
            filtered_list: Vec::new(),
            search_query: String::new(),
            selected_file_idx: 0,
            base_path,
            input_mode: false,
        };

        // Start image loading for initial doc
        app.trigger_image_loading();

        app
    }

    pub fn trigger_image_loading(&self) {
        let images_clone = self.images.clone();
        let elements = self.document.elements.clone();
        let base_path = self.base_path.clone();

        let mut picker_clone = if let Some(p) = &self.picker {
            p.clone()
        } else {
            Picker::halfblocks()
        };

        thread::spawn(move || {
            load_images(&elements, &images_clone, &base_path, &mut picker_clone);
        });
    }

    pub fn scan_current_directory(&mut self) {
        let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut files = Vec::new();

        for entry in WalkDir::new(&root).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() {
                if let Some(ext) = entry.path().extension() {
                    if ext == "md" || ext == "markdown" {
                        files.push(entry.path().to_path_buf());
                    }
                }
            }
        }

        // Sort files for consistent display
        files.sort();

        self.file_list = files.clone();
        self.update_filter();
    }

    pub fn update_filter(&mut self) {
        if self.search_query.is_empty() {
            self.filtered_list = self.file_list.clone();
        } else {
            let query = self.search_query.to_lowercase();
            self.filtered_list = self
                .file_list
                .iter()
                .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
                .cloned()
                .collect();
        }

        // Reset selection if out of bounds
        if self.selected_file_idx >= self.filtered_list.len() {
            self.selected_file_idx = 0;
        }
    }

    pub fn load_file(&mut self, path: PathBuf) -> anyhow::Result<()> {
        let content = std::fs::read_to_string(&path)?;
        let document = kmd_core::compiler::compile(&content);

        self.document = document;
        self.base_path = path.parent().map(|p| p.to_path_buf());
        self.scroll = 0;
        self.mode = AppMode::Viewer;

        // Clear old images
        {
            let mut imgs = self.images.lock().unwrap();
            imgs.clear();
        }

        self.trigger_image_loading();

        Ok(())
    }
}

fn load_images(
    blocks: &[BlockElement],
    images: &Arc<Mutex<HashMap<String, ImageState>>>,
    base_path: &Option<PathBuf>,
    picker: &mut Picker,
) {
    for block in blocks {
        match block {
            BlockElement::Paragraph(inlines)
            | BlockElement::Heading {
                content: inlines, ..
            } => {
                scan_inlines(inlines, images, base_path, picker);
            }
            BlockElement::List { items, .. } => {
                for item_blocks in items {
                    load_images(item_blocks, images, base_path, picker);
                }
            }
            BlockElement::BlockQuote(inner_blocks) => {
                load_images(inner_blocks, images, base_path, picker);
            }
            _ => {}
        }
    }
}

fn scan_inlines(
    inlines: &[InlineElement],
    images: &Arc<Mutex<HashMap<String, ImageState>>>,
    base_path: &Option<PathBuf>,
    picker: &mut Picker,
) {
    for inline in inlines {
        match inline {
            InlineElement::Image { url, .. } => {
                // Check if already loaded to avoid duplicate work
                {
                    let guard = images.lock().unwrap();
                    if guard.contains_key(url) {
                        continue;
                    }
                }

                let path = if let Some(base) = base_path {
                    base.join(url)
                } else {
                    PathBuf::from(url)
                };

                // Robust image loading logic
                // Step 1: Full load directly
                let mut success = false;

                if let Ok(reader) = image::ImageReader::open(&path) {
                    if let Ok(guessed_reader) = reader.with_guessed_format() {
                        // We decode first to get the image
                        if let Ok(img) = guessed_reader.decode() {
                            let width = img.width();
                            let height = img.height();

                            let resized =
                                img.resize(800, 600, image::imageops::FilterType::Lanczos3);
                            if let Ok(protocol) = picker.new_protocol(
                                resized,
                                ratatui::layout::Rect::new(0, 0, 80, 25),
                                ratatui_image::Resize::Fit(None),
                            ) {
                                let mut guard = images.lock().unwrap();
                                guard.insert(
                                    url.clone(),
                                    ImageState::Loaded(protocol, width, height),
                                );
                                success = true;
                            }
                        }
                    }
                }

                if !success {
                    let mut guard = images.lock().unwrap();
                    guard.insert(url.clone(), ImageState::Failed);
                }
            }
            InlineElement::Bold(inner)
            | InlineElement::Italic(inner)
            | InlineElement::Link { text: inner, .. } => {
                scan_inlines(inner, images, base_path, picker);
            }
            _ => {}
        }
    }
}
