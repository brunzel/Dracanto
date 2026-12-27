//! Text rendering: cosmic-text shaping + swash rasterization into a
//! lazily-filled glyph atlas. Text quads join the shared draw list, so
//! z-order with shapes is exactly push order.

use std::collections::HashMap;

thread_local! { static JAPANESE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Select regional CJK glyphs without changing text or rebuilding font caches.
pub fn set_text_language(code: &str) {
    JAPANESE.set(code == "ja");
}

const SUPPLEMENTAL_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/noto/NotoSans.ttf"),
    include_bytes!("../assets/fonts/noto/NotoSansDevanagari.ttf"),
    include_bytes!("../assets/fonts/noto/NotoSansBengali.ttf"),
    include_bytes!("../assets/fonts/noto/NotoSansTelugu.ttf"),
    include_bytes!("../assets/fonts/noto/NotoSansTamil.ttf"),
    include_bytes!("../assets/fonts/noto/NotoSansCJKjp.otf"),
    include_bytes!("../assets/fonts/noto/NotoSansCJKsc.otf"),
];

/// Letters that the embedded files of `family` lack but another embedded font
/// has, and the name of that one: Noto Sans for Cyrillic, Greek and parts of
/// Vietnamese and Turkish, and a Japanese font for arrows. Without a choice the
/// shaper takes any font of the system, with another look on every computer; the
/// one of macOS even has outlines that do not fit their widths.
fn borrowed_letters(
    fonts: &mut cosmic_text::FontSystem,
    family: FontFamily,
) -> HashMap<char, &'static str> {
    let mut select = |family: &str, letters: Vec<char>, covered: bool| -> Vec<char> {
        let query = cosmic_text::fontdb::Query {
            families: &[Family::Name(family)],
            ..Default::default()
        };
        let font = fonts
            .db()
            .query(&query)
            .and_then(|id| fonts.get_font(id, cosmic_text::Weight::NORMAL))
            .expect("embedded font");
        let map = font.as_swash().charmap();
        letters
            .into_iter()
            .filter(|&c| (map.map(c) != 0) == covered)
            .collect()
    };
    let letters = ('\u{100}'..='\u{2af}')
        .chain('\u{370}'..='\u{52f}')
        .chain('\u{1e00}'..='\u{1fff}')
        .chain('\u{2190}'..='\u{21ff}')
        .collect();
    let mut missing = select(family.family_name(), letters, false);
    // Arrows stand side by side, so all of them come from one font.
    let arrows = '\u{2190}'..='\u{2193}';
    if missing.iter().any(|letter| arrows.contains(letter)) {
        missing.retain(|letter| !arrows.contains(letter));
        missing.extend(arrows);
    }
    let mut borrowed = HashMap::new();
    for lender in ["Noto Sans", "Noto Sans CJK JP"] {
        let found = select(lender, missing.clone(), true);
        missing.retain(|letter| !found.contains(letter));
        borrowed.extend(found.into_iter().map(|letter| (letter, lender)));
    }
    borrowed
}

/// Load a font that has all weights in one file, or only one weight, and enter
/// it under each weight that the interface uses. The shaper takes the family that
/// it is asked for only in exactly this weight; otherwise it prefers the common
/// fonts of the system, on Windows Segoe UI for every bold Cyrillic letter.
fn load_for_all_weights(db: &mut cosmic_text::fontdb::Database, bytes: &'static [u8]) {
    let source = cosmic_text::fontdb::Source::Binary(std::sync::Arc::new(bytes));
    for id in db.load_font_source(source) {
        let face = db.face(id).expect("loaded font").clone();
        for weight in [Weight::Regular, Weight::SemiBold, Weight::Bold] {
            let weight = cosmic_text::Weight(weight.value());
            if weight != face.weight {
                db.push_face_info(cosmic_text::fontdb::FaceInfo {
                    weight,
                    ..face.clone()
                });
            }
        }
    }
}

fn script_family(ch: char, font: FontSpec) -> &'static str {
    match ch as u32 {
        0x0900..=0x097f | 0xa8e0..=0xa8ff => "Noto Sans Devanagari",
        0x0980..=0x09ff => "Noto Sans Bengali",
        0x0b80..=0x0bff => "Noto Sans Tamil",
        0x0c00..=0x0c7f => "Noto Sans Telugu",
        0x3000..=0x30ff | 0x3400..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xffef => {
            if JAPANESE.get() || matches!(ch as u32, 0x3040..=0x30ff) {
                "Noto Sans CJK JP"
            } else {
                "Noto Sans CJK SC"
            }
        }
        _ => font.family.family_name(),
    }
}

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, SwashCache, SwashContent};

use crate::draw::{Color, DrawList};
use crate::pad_signs;
use crate::theme::{FontFamily, Weight};

/// Font request: family + weight + pixel size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontSpec {
    pub family: FontFamily,
    pub weight: Weight,
    pub size: f32,
}

impl FontSpec {
    pub fn heading(size: f32) -> Self {
        FontSpec {
            family: FontFamily::Heading,
            weight: Weight::SemiBold,
            size,
        }
    }

    pub fn body(size: f32) -> Self {
        FontSpec {
            family: FontFamily::Body,
            weight: Weight::Regular,
            size,
        }
    }
}

const ATLAS_SIZE: u32 = 2048;

struct AtlasEntry {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// Lazily filled glyph atlas (R8 coverage). Overflow skips new glyphs until
/// the next `begin_frame`, preserving slots referenced by the current draw list.
pub struct GlyphAtlas {
    map: HashMap<cosmic_text::CacheKey, AtlasEntry>,
    cursor_x: u32,
    cursor_y: u32,
    row_h: u32,
    texture: Option<wgpu::Texture>,
    view: Option<wgpu::TextureView>,
    sampler: Option<wgpu::Sampler>,
    pending_clear: bool,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphAtlas {
    pub fn new() -> Self {
        GlyphAtlas {
            map: HashMap::new(),
            cursor_x: 0,
            cursor_y: 0,
            row_h: 0,
            texture: None,
            view: None,
            sampler: None,
            pending_clear: false,
        }
    }

    /// Create the texture/sampler if needed. Safe after text emission: this
    /// never clears or reuses slots referenced by an existing draw list.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.texture.is_none() {
            self.create_texture(device, queue);
        }
        if self.sampler.is_none() {
            self.sampler = Some(device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("rsing-atlas"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }));
        }
    }

    /// Call once before emitting a new frame's text, after submitting the
    /// previous frame and discarding its draw lists. Applies a deferred overflow
    /// reset; `prepare` alone does not reclaim atlas space.
    pub fn begin_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.prepare(device, queue);
        if self.pending_clear {
            self.map.clear();
            self.cursor_x = 0;
            self.cursor_y = 0;
            self.row_h = 0;
            self.clear_texture(device, queue);
            self.pending_clear = false;
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        self.view.as_ref().expect("atlas view (call prepare first)")
    }

    pub fn sampler(&self) -> &wgpu::Sampler {
        self.sampler
            .as_ref()
            .expect("atlas sampler (call prepare first)")
    }

    fn create_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rsing-glyph-atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.view = Some(texture.create_view(&wgpu::TextureViewDescriptor::default()));
        self.texture = Some(texture);
        // Fully transparent (0 coverage) — glyph quads outside entries
        // would be invisible anyway.
        self.clear_texture(device, queue);
    }

    fn clear_texture(&mut self, _device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(texture) = &self.texture else {
            return;
        };
        let zeros = vec![0u8; (ATLAS_SIZE * ATLAS_SIZE) as usize];
        queue.write_texture(
            texture.as_image_copy(),
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ATLAS_SIZE),
                rows_per_image: Some(ATLAS_SIZE),
            },
            wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Allocate a slot for a glyph of the given size, uploading its
    /// coverage bytes. Returns the normalized uv rect, or None if it cannot fit.
    fn upload(
        &mut self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: cosmic_text::CacheKey,
        w: u32,
        h: u32,
        coverage: &[u8],
    ) -> Option<[f32; 4]> {
        if self.pending_clear || w == 0 || h == 0 || w >= ATLAS_SIZE || h >= ATLAS_SIZE {
            return None;
        }
        if self.cursor_x + w + 1 > ATLAS_SIZE {
            // next shelf
            self.cursor_y += self.row_h + 1;
            self.cursor_x = 0;
            self.row_h = 0;
        }
        if self.cursor_y + h + 1 > ATLAS_SIZE {
            // Existing quads still reference these slots until frame submission.
            self.pending_clear = true;
            return None;
        }
        let (x, y) = (self.cursor_x, self.cursor_y);
        self.cursor_x += w + 1;
        self.row_h = self.row_h.max(h);
        self.map.insert(key, AtlasEntry { x, y, w, h });

        if let Some(texture) = &self.texture {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    ..texture.as_image_copy()
                },
                coverage,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        Some([
            x as f32 / ATLAS_SIZE as f32,
            y as f32 / ATLAS_SIZE as f32,
            w as f32 / ATLAS_SIZE as f32,
            h as f32 / ATLAS_SIZE as f32,
        ])
    }

    /// Ensure the texture exists before glyphs are uploaded to it.
    fn ensure_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.texture.is_none() {
            self.create_texture(device, queue);
        }
    }
}

/// Shapes text and emits glyph quads into draw lists.
pub struct TextRenderer {
    /// By [`FontFamily`]; see [`borrowed_letters`].
    borrowed: [HashMap<char, &'static str>; 2],
    pub font_system: cosmic_text::FontSystem,
    pub swash: SwashCache,
    pub atlas: GlyphAtlas,
    buffer: Buffer,
}

impl Default for TextRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl TextRenderer {
    pub fn new() -> Self {
        Self::with_system_fonts(true)
    }

    /// Deterministic font database for offline catalog coverage checks.
    pub fn embedded_only() -> Self {
        Self::with_system_fonts(false)
    }

    fn with_system_fonts(system_fonts: bool) -> Self {
        let mut font_system = if system_fonts {
            cosmic_text::FontSystem::new()
        } else {
            cosmic_text::FontSystem::new_with_locale_and_db(
                "en-US".into(),
                cosmic_text::fontdb::Database::new(),
            )
        };
        for bytes in SUPPLEMENTAL_FONTS {
            load_for_all_weights(font_system.db_mut(), bytes);
        }
        for (_family, _weight, bytes) in crate::theme::EMBEDDED_FONTS {
            font_system.db_mut().load_font_data(bytes.to_vec());
        }
        TextRenderer {
            borrowed: [FontFamily::Heading, FontFamily::Body]
                .map(|family| borrowed_letters(&mut font_system, family)),
            font_system,
            swash: SwashCache::new(),
            atlas: GlyphAtlas::new(),
            buffer: Buffer::new_empty(Metrics::new(16.0, 16.0)),
        }
    }

    fn shape(&mut self, text: &str, font: FontSpec, max_width: Option<f32>) {
        self.shape_highlighted(text, font, &[], max_width);
    }

    /// Bounded presentation-cache counters for diagnostics and soak checks.
    pub fn cache_counts(&self) -> (usize, usize, usize) {
        (
            self.atlas.map.len(),
            self.swash.image_cache.len(),
            self.swash.outline_command_cache.len(),
        )
    }

    /// Verify actual shaped glyph coverage, including conjuncts and fallback.
    pub fn has_glyphs(&mut self, value: &str, font: FontSpec) -> bool {
        self.shape(value, font, Some(600.0));
        self.buffer
            .layout_runs()
            .all(|run| run.glyphs.iter().all(|g| g.glyph_id != 0))
    }

    /// Whether the embedded fonts have all signs of `value`. Others come from
    /// some font of the system, if it has them.
    pub fn embeds(&mut self, value: &str, font: FontSpec) -> bool {
        self.shape(value, font, None);
        let db = self.font_system.db();
        let own = |id| {
            let name = |face: &cosmic_text::fontdb::FaceInfo| face.families[0].0.clone();
            let used = db.face(id).map(name);
            db.faces().any(|face| {
                let embedded = matches!(face.source, cosmic_text::fontdb::Source::Binary(_));
                embedded && Some(name(face)) == used
            })
        };
        let mut glyphs = self.buffer.layout_runs().flat_map(|run| run.glyphs);
        glyphs.all(|glyph| glyph.glyph_id != 0 && own(glyph.font_id))
    }

    /// Laid-out size of `text` (width, height) in px.
    pub fn measure(&mut self, text: &str, font: FontSpec, max_width: Option<f32>) -> (f32, f32) {
        self.shape(text, font, max_width);
        let mut width = 0.0f32;
        let mut height = 0.0f32;
        for run in self.buffer.layout_runs() {
            width = width.max(run.line_w);
            height = run.line_top + run.line_height;
        }
        (width, height.max(font.size * 1.25))
    }

    /// Append `text` as glyph quads to `list` at (x, y) (top-left of the
    /// layout box). Returns the laid-out size. Call `atlas.begin_frame` before
    /// the first text emission each frame to allow recovery from atlas overflow.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &mut DrawList,
        x: f32,
        y: f32,
        text: &str,
        font: FontSpec,
        color: Color,
        max_width: Option<f32>,
    ) -> (f32, f32) {
        self.atlas.ensure_texture(device, queue);
        self.shape(text, font, max_width);
        self.emit(device, queue, list, x, y, font.size, color, None, None)
    }

    /// Draw one shaped run with a fractional character anchored at the center
    /// of the clip. Measuring separate prefixes would change kerning/ligatures
    /// at each character boundary and make scrolling jump.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_centered_clipped(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &mut DrawList,
        y: f32,
        text: &str,
        character: f32,
        font: FontSpec,
        color: Color,
        clip: (f32, f32),
    ) -> (f32, f32) {
        self.atlas.ensure_texture(device, queue);
        self.shape(text, font, None);
        let anchor = self.shaped_character_x(text, character);
        self.emit(
            device,
            queue,
            list,
            (clip.0 + clip.1) * 0.5 - anchor,
            y,
            font.size,
            color,
            Some(clip),
            None,
        )
    }

    fn shaped_character_x(&self, text: &str, character: f32) -> f32 {
        let index = character.max(0.0).floor() as usize;
        let byte = text
            .char_indices()
            .nth(index)
            .map_or(text.len(), |(i, _)| i);
        let mut end = 0.0_f32;
        for run in self.buffer.layout_runs() {
            end = end.max(run.line_w);
            for glyph in run.glyphs {
                if glyph.start <= byte && byte < glyph.end {
                    let cluster = &text[glyph.start..glyph.end];
                    let before = text[glyph.start..byte].chars().count() as f32;
                    let fraction =
                        (before + character.fract()) / cluster.chars().count().max(1) as f32;
                    return glyph.x
                        + glyph.w
                            * if glyph.level.is_rtl() {
                                1.0 - fraction
                            } else {
                                fraction
                            };
                }
            }
        }
        end
    }

    /// Like draw() but no wrapping; glyphs are clipped horizontally to
    /// [clip.0, clip.1) px — fully outside skipped, partial glyphs cropped
    /// with proportionally cropped atlas UVs. Returns laid-out size.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_clipped(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &mut DrawList,
        x: f32,
        y: f32,
        text: &str,
        font: FontSpec,
        color: Color,
        clip: (f32, f32),
    ) -> (f32, f32) {
        self.atlas.ensure_texture(device, queue);
        self.shape(text, font, None);
        self.emit(
            device,
            queue,
            list,
            x,
            y,
            font.size,
            color,
            Some(clip),
            None,
        )
    }

    /// Draw one shaped text layout with colored UTF-8 byte ranges. Ranges
    /// must be sorted, non-overlapping and on character boundaries.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_highlighted(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &mut DrawList,
        x: f32,
        y: f32,
        text: &str,
        font: FontSpec,
        color: Color,
        ranges: &[std::ops::Range<usize>],
        highlight: Color,
        max_width: Option<f32>,
    ) -> (f32, f32) {
        self.atlas.ensure_texture(device, queue);
        self.shape_highlighted(text, font, ranges, max_width);
        self.emit(
            device,
            queue,
            list,
            x,
            y,
            font.size,
            color,
            None,
            Some(highlight),
        )
    }

    fn shape_highlighted(
        &mut self,
        text: &str,
        font: FontSpec,
        ranges: &[std::ops::Range<usize>],
        max_width: Option<f32>,
    ) {
        // The signs of a game controller take the place of a letter that is as
        // wide as high, and as long in bytes. `emit` draws them.
        let written = text;
        let filled = written.contains(pad_signs::is_sign).then(|| {
            let fill = |ch| {
                if pad_signs::is_sign(ch) {
                    pad_signs::FILLER
                } else {
                    ch
                }
            };
            written.chars().map(fill).collect::<String>()
        });
        let text = filled.as_deref().unwrap_or(written);
        // Text without a size never ends in the shaping library.
        let size = font.size.max(1.0);
        self.buffer
            .set_metrics(&mut self.font_system, Metrics::new(size, size * 1.25));
        self.buffer.set_size(&mut self.font_system, max_width, None);
        // Keep individual Latin letters addressable when a hit starts inside
        // fi/ffi; optional ligatures otherwise inherit only the first letter's
        // attributes. Required script shaping and kerning remain enabled.
        let mut features = cosmic_text::FontFeatures::new();
        if !ranges.is_empty() {
            features.disable(cosmic_text::FeatureTag::STANDARD_LIGATURES);
            features.disable(cosmic_text::FeatureTag::CONTEXTUAL_LIGATURES);
        }
        let attrs = Attrs::new()
            .family(Family::Name(font.family.family_name()))
            .weight(cosmic_text::Weight(font.weight.value()))
            .font_features(features);
        // Attribute runs preserve required shaping across entire script words.
        // Latin names retain the original fonts even inside non-Latin text.
        let mut spans = Vec::new();
        let mut start = 0;
        let mut previous = None;
        for ((index, ch), sign) in text.char_indices().zip(written.chars()) {
            let family = if matches!(ch, '\u{200c}' | '\u{200d}' | '\u{fe0f}') {
                previous.map_or(font.family.family_name(), |(family, _)| family)
            } else if let Some(lender) = self.borrowed[font.family as usize].get(&ch) {
                lender
            } else {
                script_family(ch, font)
            };
            // What `emit` has to know: a highlight, or the sign to draw.
            let mark = if pad_signs::is_sign(sign) {
                sign as usize
            } else {
                usize::from(ranges.iter().any(|r| r.contains(&index)))
            };
            let current = (family, mark);
            if let Some((old_family, old_mark)) = previous {
                if current != (old_family, old_mark) {
                    spans.push((
                        &text[start..index],
                        attrs
                            .clone()
                            .family(Family::Name(old_family))
                            .metadata(old_mark),
                    ));
                    start = index;
                }
            }
            previous = Some(current);
        }
        if let Some((family, mark)) = previous {
            spans.push((
                &text[start..],
                attrs.clone().family(Family::Name(family)).metadata(mark),
            ));
        }
        // Raster cache is independent of the atlas: clearing it cannot invalidate
        // glyph quads already emitted for this frame.
        if self.swash.image_cache.len() > 8192 {
            self.swash.image_cache.clear();
            self.swash.outline_command_cache.clear();
        }
        self.buffer.set_rich_text(
            &mut self.font_system,
            spans,
            &attrs,
            Shaping::Advanced,
            None,
        );
        self.buffer.shape_until_scroll(&mut self.font_system, false);
    }

    /// Emit glyph quads for the already-shaped buffer. `clip` crops glyphs
    /// horizontally to [clip.0, clip.1) px when present.
    #[allow(clippy::too_many_arguments)]
    fn emit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &mut DrawList,
        x: f32,
        y: f32,
        font_size: f32,
        color: Color,
        clip: Option<(f32, f32)>,
        highlight: Option<Color>,
    ) -> (f32, f32) {
        let mut width = 0.0f32;
        let mut height = 0.0f32;
        let runs: Vec<_> = self.buffer.layout_runs().collect();
        for run in runs {
            width = width.max(run.line_w);
            height = run.line_top + run.line_height;
            for glyph in run.glyphs {
                let color = if glyph.metadata == 1 {
                    highlight.unwrap_or(color)
                } else {
                    color
                };
                if glyph.metadata > 1 {
                    let start = list.items.len();
                    let at = [x + glyph.x, y + run.line_y];
                    pad_signs::draw(list, glyph.metadata, at, font_size, color);
                    if let Some((left, right)) = clip {
                        let room = crate::Rect::new(left, 0.0, right - left, f32::MAX);
                        list.clip_since(start, room);
                    }
                    continue;
                }
                let physical = glyph.physical((x, y + run.line_y), 1.0);
                let image = self
                    .swash
                    .get_image(&mut self.font_system, physical.cache_key);
                let Some(image) = image else { continue };
                let placement = image.placement;
                let (gw, gh) = (placement.width, placement.height);
                if gw == 0 || gh == 0 {
                    continue;
                }
                let gx = (physical.x + placement.left) as f32;
                let gy = (physical.y - placement.top) as f32;
                let key = physical.cache_key;
                let uv = if self.atlas.map.contains_key(&key) {
                    let e = &self.atlas.map[&key];
                    [
                        e.x as f32 / ATLAS_SIZE as f32,
                        e.y as f32 / ATLAS_SIZE as f32,
                        e.w as f32 / ATLAS_SIZE as f32,
                        e.h as f32 / ATLAS_SIZE as f32,
                    ]
                } else {
                    // The R8 atlas tints color glyphs with the requested text
                    // color, but must read their RGBA alpha rather than RGB bytes.
                    let alpha;
                    let coverage = match image.content {
                        SwashContent::Mask => &image.data,
                        SwashContent::Color => {
                            alpha = image.data.chunks_exact(4).map(|p| p[3]).collect();
                            &alpha
                        }
                        SwashContent::SubpixelMask => continue,
                    };
                    let Some(uv) = self.atlas.upload(device, queue, key, gw, gh, coverage) else {
                        continue;
                    };
                    uv
                };
                let (gw, gh) = (gw as f32, gh as f32);
                match clip {
                    None => list.glyph(gx, gy, gw, gh, uv, color),
                    Some((clip_l, clip_r)) => {
                        let vis_l = gx.max(clip_l);
                        let vis_r = (gx + gw).min(clip_r);
                        if vis_r <= vis_l {
                            continue;
                        }
                        let fr = (vis_l - gx) / gw;
                        let fw = (vis_r - vis_l) / gw;
                        list.glyph(
                            vis_l,
                            gy,
                            vis_r - vis_l,
                            gh,
                            [uv[0] + fr * uv[2], uv[1], fw * uv[2], uv[3]],
                            color,
                        );
                    }
                }
            }
        }
        (width, height.max(font_size * 1.25))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{create_gpu, offscreen_target, readback_rgba8, Renderer, Target};

    #[test]
    fn regional_cjk_and_complex_scripts_preserve_embedded_primary_fonts() {
        let mut text = TextRenderer::embedded_only();
        for (code, expected) in [
            ("zh-Hans", "Noto Sans CJK SC"),
            ("ja", "Noto Sans CJK JP"),
            ("zh-Hans", "Noto Sans CJK SC"),
        ] {
            set_text_language(code);
            text.shape("骨直 Canti", FontSpec::body(28.), None);
            for glyph in text.buffer.layout_runs().flat_map(|r| r.glyphs.iter()) {
                let face = text.font_system.db().face(glyph.font_id).unwrap();
                let family = if glyph.start < "骨直".len() {
                    expected
                } else {
                    "Dracanto Sans"
                };
                assert!(
                    face.families
                        .iter()
                        .any(|(name, _)| name.starts_with(family)),
                    "{:?}",
                    face.families
                );
            }
        }
        for value in [
            "क्षेत्र मराठी",
            "ক্ষেত্র বাংলা",
            "తెలుగు స్వరం",
            "தமிழ் குரல்",
            "Tiếng Việt a\u{0306}\u{0301}",
            "Hausa ƙ ɗ ɓ",
            "Türkçe İ ı Ş",
        ] {
            assert!(text.has_glyphs(value, FontSpec::body(28.)), "{value}");
        }
        set_text_language("en");
    }

    #[test]
    fn signs_of_a_controller_have_their_own_room_in_the_line() {
        use crate::pad_signs::{PadSign, PadStyle};
        let mut text = TextRenderer::embedded_only();
        let font = FontSpec::body(20.0);
        let sign = |sign: PadSign| sign.text(PadStyle::Xbox);
        let (a, lb) = (sign(PadSign::South), sign(PadSign::LeftShoulder));
        let width = |text: &mut TextRenderer, value: &str| text.measure(value, font, None).0;
        assert!((width(&mut text, &a) - 20.0).abs() < 0.5);
        assert!((width(&mut text, &lb) - 40.0).abs() < 0.5);
        let line = format!("{a} = choose");
        text.shape(&line, font, None);
        let runs: Vec<_> = text.buffer.layout_runs().collect();
        let marks: Vec<_> = runs[0].glyphs.iter().map(|g| g.metadata).collect();
        assert_eq!(marks[0], a.chars().next().unwrap() as usize);
        assert!(marks[1..].iter().all(|mark| *mark == 0), "{marks:?}");
        assert!(text.has_glyphs(&line, font));
    }

    #[test]
    fn centered_anchor_is_continuous_through_spaces_and_ligatures() {
        let mut renderer = TextRenderer::new();
        let value = "AV office affinity Über Welt";
        renderer.shape(value, FontSpec::body(23.0), None);
        let mut previous = 0.0;
        for step in 0..=value.chars().count() * 100 {
            let x = renderer.shaped_character_x(value, step as f32 / 100.0);
            assert!(
                x + 0.01 >= previous,
                "backward jump at {step}: {previous} -> {x}"
            );
            assert!(
                x - previous < 1.0,
                "discontinuity at {step}: {previous} -> {x}"
            );
            previous = x;
        }
    }

    #[test]
    fn highlighted_ranges_preserve_unicode_and_partial_ligatures() {
        let mut text = TextRenderer::new();
        for (content, range) in [("Über office", 8..9), ("Über Über", 6..11)] {
            text.shape_highlighted(
                content,
                FontSpec::body(24.0),
                std::slice::from_ref(&range),
                None,
            );
            let glyphs: Vec<_> = text
                .buffer
                .layout_runs()
                .flat_map(|r| r.glyphs.iter())
                .collect();
            assert!(glyphs.iter().any(|g| g.metadata == 1));
            for glyph in glyphs {
                if glyph.metadata == 1 {
                    assert!(
                        glyph.start >= range.start && glyph.end <= range.end,
                        "highlight crossed its character range: {glyph:?}"
                    );
                } else {
                    assert!(glyph.end <= range.start || glyph.start >= range.end);
                }
            }
        }
        text.shape("plain", FontSpec::body(24.0), None);
        assert!(text
            .buffer
            .layout_runs()
            .flat_map(|r| r.glyphs.iter())
            .all(|g| g.metadata == 0));
    }

    #[test]
    fn color_glyphs_use_alpha_coverage() {
        let Some(gpu) = create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let font = FontSpec::body(24.0);
        text.shape("A", font, None);
        let run = text.buffer.layout_runs().next().unwrap();
        let key = run.glyphs[0]
            .physical((8.0, 8.0 + run.line_y), 1.0)
            .cache_key;
        let mut image = text
            .swash
            .get_image(&mut text.font_system, key)
            .clone()
            .unwrap();
        image.content = SwashContent::Color;
        image.placement.width = 3;
        image.placement.height = 1;
        image.data = vec![255, 0, 0, 0, 0, 255, 0, 128, 0, 0, 255, 255];
        text.swash.image_cache.insert(key, Some(image));
        text.atlas.begin_frame(&gpu.device, &gpu.queue);
        let mut list = DrawList::new();
        text.draw(
            &gpu.device,
            &gpu.queue,
            &mut list,
            8.0,
            8.0,
            "A",
            font,
            Color::WHITE,
            None,
        );
        assert_eq!(list.items.len(), 1);
        let [x, y, _, _] = list.items[0].pos_size;
        let (texture, view) = offscreen_target(&gpu.device, 64, 64);
        let mut renderer = Renderer::new(gpu);
        renderer.render(
            &mut text.atlas,
            &Target {
                view: &view,
                width: 64,
                height: 64,
            },
            Some(Color::TRANSPARENT),
            &list,
        );
        let pixels = readback_rgba8(renderer.gpu(), &texture, 64, 64);
        for (offset, expected) in [0u8, 128, 255].into_iter().enumerate() {
            let i = (y as usize * 64 + x as usize + offset) * 4;
            assert!(pixels[i..i + 4].iter().all(|c| c.abs_diff(expected) <= 1));
        }
    }

    #[test]
    fn atlas_shelves_preserve_pixels_until_next_frame_and_recover() {
        let Some(gpu) = create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        text.shape("ABC", FontSpec::body(24.0), None);
        let keys: Vec<_> = text
            .buffer
            .layout_runs()
            .flat_map(|run| {
                run.glyphs
                    .iter()
                    .map(move |g| g.physical((0.0, run.line_y), 1.0).cache_key)
            })
            .collect();
        let atlas = &mut text.atlas;
        atlas.begin_frame(&gpu.device, &gpu.queue);
        assert!(atlas
            .upload(&gpu.device, &gpu.queue, keys[0], ATLAS_SIZE, 1, &[])
            .is_none());
        assert!(
            !atlas.pending_clear,
            "an oversized glyph must not cause reset churn"
        );
        let first = atlas
            .upload(
                &gpu.device,
                &gpu.queue,
                keys[0],
                ATLAS_SIZE - 2,
                2,
                &vec![64; ((ATLAS_SIZE - 2) * 2) as usize],
            )
            .unwrap();
        let second = atlas
            .upload(
                &gpu.device,
                &gpu.queue,
                keys[1],
                3,
                2,
                &[0, 128, 255, 255, 64, 0],
            )
            .unwrap();
        assert_eq!(atlas.map[&keys[1]].y, 3, "second glyph must wrap shelves");
        assert!(second[1] > 0.0);
        let mut list = DrawList::new();
        list.glyph(0.0, 0.0, (ATLAS_SIZE - 2) as f32, 2.0, first, Color::WHITE);
        list.glyph(8.0, 8.0, 3.0, 2.0, second, Color::WHITE);

        assert!(atlas
            .upload(
                &gpu.device,
                &gpu.queue,
                keys[2],
                ATLAS_SIZE - 2,
                ATLAS_SIZE - 2,
                &[]
            )
            .is_none());
        assert!(atlas.pending_clear);
        assert_eq!(atlas.map.len(), 2, "overflow must retain cached entries");
        assert!(
            atlas
                .upload(&gpu.device, &gpu.queue, keys[2], 1, 1, &[255])
                .is_none(),
            "misses must stay deferred"
        );
        atlas.prepare(&gpu.device, &gpu.queue);
        assert_eq!(atlas.map.len(), 2, "late prepare must not reset slots");

        let (texture, view) = offscreen_target(&gpu.device, 32, 16);
        let target = Target {
            view: &view,
            width: 32,
            height: 16,
        };
        let mut renderer = Renderer::new(gpu);
        renderer.render(atlas, &target, Some(Color::TRANSPARENT), &list);
        let image = readback_rgba8(renderer.gpu(), &texture, 32, 16);
        for y in 0..16 {
            for x in 0..32 {
                let expected = if y < 2 {
                    64
                } else if (8..11).contains(&x) && (8..10).contains(&y) {
                    [0, 128, 255, 255, 64, 0][(y - 8) * 3 + x - 8]
                } else {
                    0
                };
                let pixel = &image[(y * 32 + x) * 4..(y * 32 + x + 1) * 4];
                assert!(
                    pixel.iter().all(|c| c.abs_diff(expected) <= 1),
                    "({x}, {y}): {pixel:?}, expected {expected}"
                );
            }
        }

        list.clear();
        let gpu = renderer.gpu();
        atlas.begin_frame(&gpu.device, &gpu.queue);
        assert!(atlas.map.is_empty());
        assert_eq!((atlas.cursor_x, atlas.cursor_y, atlas.row_h), (0, 0, 0));
        assert!(!atlas.pending_clear);
        let recovered = atlas
            .upload(&gpu.device, &gpu.queue, keys[2], 1, 1, &[255])
            .unwrap();
        assert_eq!(&recovered[..2], &[0.0, 0.0]);
        // Sampling an old slot also verifies that its pixels were cleared.
        list.glyph(8.0, 8.0, 3.0, 2.0, second, Color::WHITE);
        list.glyph(4.0, 4.0, 1.0, 1.0, recovered, Color::WHITE);
        renderer.render(atlas, &target, Some(Color::TRANSPARENT), &list);
        let image = readback_rgba8(renderer.gpu(), &texture, 32, 16);
        for (i, pixel) in image.chunks_exact(4).enumerate() {
            assert_eq!(pixel, if i == 4 * 32 + 4 { &[255; 4] } else { &[0; 4] });
        }
    }
    #[test]
    fn letters_of_all_languages_come_from_embedded_fonts() {
        // With the fonts of the system installed, as in the game.
        let mut text = TextRenderer::new();
        let samples = [
            "Лучший результат ёЁъЪ Нот подряд: 12",
            "Κορυφαίο σκορ",
            "İ ı ğ ş ç ö ü Ş Ğ",
            "Ƙ ƙ Ɗ ɗ Ɓ ɓ",
            "Ậ ế ợ ữ ằ đ Đ ỹ Ẩ ẻ Ỷ",
            "á ñ ç ã õ ê œ ß ą ł ż č ř ő",
            "←/→ ↑/↓",
        ];
        for sample in samples {
            for font in [FontSpec::body(20.0), FontSpec::heading(40.0)] {
                text.shape(sample, font, None);
                for run in text.buffer.layout_runs() {
                    for glyph in run.glyphs {
                        let face = text.font_system.db().face(glyph.font_id).unwrap();
                        let name = &face.families[0].0;
                        assert!(
                            ["Fraunces", "Dracanto Sans", "Noto Sans"]
                                .iter()
                                .any(|embedded| name.starts_with(embedded)),
                            "{:?} uses {name}",
                            &sample[glyph.start..glyph.end]
                        );
                    }
                }
            }
        }
    }
    /// On every system, although only Windows has a common font in each weight.
    #[test]
    fn embedded_fonts_are_there_in_every_weight_of_the_interface() {
        let mut text = TextRenderer::new();
        for sign in ["A", "Ж", "Σ", "あ", "愛", "क", "ক", "க", "క", "←"] {
            for weight in [Weight::Regular, Weight::SemiBold, Weight::Bold] {
                for family in [FontFamily::Heading, FontFamily::Body] {
                    let font = FontSpec {
                        family,
                        weight,
                        size: 20.0,
                    };
                    assert!(text.embeds(sign, font), "{sign} {font:?}");
                    let runs = text.buffer.layout_runs();
                    let used = runs.flat_map(|run| run.glyphs).next().unwrap().font_id;
                    let face = text.font_system.db().face(used).unwrap();
                    assert_eq!(face.weight.0, weight.value(), "{sign} {font:?}");
                }
            }
        }
    }
    #[test]
    fn only_signs_of_the_embedded_fonts_count_as_embedded() {
        let mut text = TextRenderer::new();
        for sign in ["A", "ß", "Ж", "Σ", "あ", "क", "←", "€"] {
            assert!(text.embeds(sign, FontSpec::body(14.0)), "{sign}");
        }
        for sign in ["ش", "ש", "ฟ", "A ش"] {
            assert!(!text.embeds(sign, FontSpec::body(14.0)), "{sign}");
        }
    }
    #[test]
    fn body_weights_resolve_to_embedded_sans() {
        let mut text = TextRenderer::new();
        for weight in [Weight::Regular, Weight::SemiBold, Weight::Bold] {
            text.shape(
                "5890 We light up the sky",
                FontSpec {
                    family: FontFamily::Body,
                    weight,
                    size: 42.0,
                },
                None,
            );
            for run in text.buffer.layout_runs() {
                for glyph in run.glyphs {
                    let face = text
                        .font_system
                        .db()
                        .face(glyph.font_id)
                        .expect("resolved font");
                    assert!(
                        face.families
                            .iter()
                            .any(|(name, _)| name.starts_with("Dracanto Sans")),
                        "unexpected fallback: {:?}",
                        face.families
                    );
                }
            }
        }
    }
}
