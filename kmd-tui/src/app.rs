use kmd_core::ir::{BlockElement, InlineElement, KmdDocument};
use ratatui_image::picker::Picker;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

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
        let images_clone = images.clone();

        // Clone needed data for the thread
        let elements = document.elements.clone();
        let mut picker_clone = if let Some(p) = &picker {
            p.clone()
        } else {
            Picker::halfblocks()
        };

        // Spawn background thread for image loading
        thread::spawn(move || {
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

                                        let resized = img.resize(
                                            800,
                                            600,
                                            image::imageops::FilterType::Lanczos3,
                                        );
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

            load_images(&elements, &images_clone, &base_path, &mut picker_clone);
        });

        Self {
            document,
            scroll: 0,
            exit: false,
            picker,
            images,
            link_regions,
            tick: 0,
        }
    }
}
