//! The modern UI's art and style (docs/modern-ui.md): the production pack v2 (assets/modern: manifest.json with
//! logical sizes and nine-slice insets, 2x atlases, theme.json's palette), the window frames built from it, and the
//! bundled OFL fonts (assets/fonts).

use egui::{
    Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, Rect, TextureHandle, TextureId,
    TextureOptions, Vec2, pos2, vec2,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

const THEME: &str = include_str!("../../../assets/modern/theme.json");
const MANIFEST: &str = include_str!("../../../assets/modern/manifest.json");
const ATLASES: [(&str, &[u8]); 13] = [
    ("atlases/frames_0@2x.png", include_bytes!("../../../assets/modern/atlases/frames_0@2x.png")),
    ("atlases/controls_0@2x.png", include_bytes!("../../../assets/modern/atlases/controls_0@2x.png")),
    ("atlases/gauges_0@2x.png", include_bytes!("../../../assets/modern/atlases/gauges_0@2x.png")),
    ("atlases/icons_0@2x.png", include_bytes!("../../../assets/modern/atlases/icons_0@2x.png")),
    ("atlases/indicators_0@2x.png", include_bytes!("../../../assets/modern/atlases/indicators_0@2x.png")),
    ("atlases/jobs_0@2x.png", include_bytes!("../../../assets/modern/atlases/jobs_0@2x.png")),
    ("atlases/status_0@2x.png", include_bytes!("../../../assets/modern/atlases/status_0@2x.png")),
    ("atlases/weather_0@2x.png", include_bytes!("../../../assets/modern/atlases/weather_0@2x.png")),
    ("atlases/markers_0@2x.png", include_bytes!("../../../assets/modern/atlases/markers_0@2x.png")),
    ("atlases/actions_0@2x.png", include_bytes!("../../../assets/modern/atlases/actions_0@2x.png")),
    ("atlases/actions_1@2x.png", include_bytes!("../../../assets/modern/atlases/actions_1@2x.png")),
    ("atlases/actions_2@2x.png", include_bytes!("../../../assets/modern/atlases/actions_2@2x.png")),
    ("atlases/actions_3@2x.png", include_bytes!("../../../assets/modern/atlases/actions_3@2x.png")),
];
const FONTS: [(&str, &[u8]); 5] = [
    ("FiraSans-Regular", include_bytes!("../../../assets/fonts/FiraSans-Regular.ttf")),
    ("FiraSans-SemiBold", include_bytes!("../../../assets/fonts/FiraSans-SemiBold.ttf")),
    ("Inter-SemiBold", include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf")),
    ("Inter-BoldItalic", include_bytes!("../../../assets/fonts/Inter-BoldItalic.ttf")),
    ("JetBrainsMono-Regular", include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf")),
];
/// The window frames (80 x 80 logical, 24 insets, NINE_SLICE.md); their border is cut out with the border-only
/// frame's alpha, which every variant shares.
const FRAMES: [&str; 5] = ["window_normal", "window_focused", "window_inactive", "window_alert", "window_tooltip"];
const FRAME_MASK: &str = "frames/window_normal_border";

/// Emphasis beside egui's Proportional (Fira Sans) and Monospace (JetBrains Mono): titles and names; the bars' labels.
pub const STRONG: &str = "strong";
pub const LABEL: &str = "label";
/// Party-list names out of the zone: their face, kept whatever the interface's is.
pub const NAME: &str = "name";

/// The standard room between a window's frame and its contents, and a window's with a grip under them.
const MARGIN: egui::Margin = egui::Margin { left: 22, right: 22, top: 16, bottom: 18 };
const ROOM_MARGIN: egui::Margin = egui::Margin { bottom: 26, ..MARGIN };

#[derive(Deserialize, Default)]
#[serde(default)]
struct ThemeFile {
    palette: HashMap<String, String>,
}

/// The sizes a skin may set (ui.skin.metric), not retail: name, the standard value, and the least and most a skin
/// may give. `text`, `title` and `small` are the point sizes of body text, titles and small print; `pad` is the room
/// between a window's frame and its contents, as a share of the standard room.
/// `radius` and `line` are the line-drawn window borders' (borders.rs): their corners' radius and their line's width.
/// `rows` is every list row's, button's and tab's height as a share of the standard one, and `target` the least
/// height of anything pressed, in the interface's points (0: none): a skin for a touch screen gives rows of 1.5
/// and a target of 44, the least a finger hits surely.
pub const METRICS: [(&str, f32, f32, f32); 8] = [
    ("text", 16.0, 8.0, 40.0),
    ("title", 18.0, 8.0, 48.0),
    ("small", 14.5, 6.0, 36.0),
    ("pad", 1.0, 0.0, 3.0),
    ("radius", 6.0, 0.0, 16.0),
    ("line", 1.0, 0.0, 4.0),
    ("rows", 1.0, 0.6, 2.0),
    ("target", 0.0, 0.0, 64.0),
];

pub struct Theme {
    colors: HashMap<String, Color32>,
    /// Colours mods set (ui.skin.colour).
    skin: std::cell::RefCell<HashMap<String, Color32>>,
    /// Point sizes: body text, titles, small print.
    pub ui: f32,
    pub title: f32,
    pub small: f32,
    /// A finger is what points now (`set_finger`).
    finger: std::cell::Cell<bool>,
    /// The screen's corner radius the panels keep out of (`set_corner`): 0 unless a skin asks.
    corner: std::cell::Cell<f32>,
    /// The room inside a window's frame, as a share of the standard room.
    pub pad: f32,
    /// The line-drawn window borders' corner radius and line width.
    pub radius: f32,
    pub line: f32,
    /// The rows' and controls' heights as a share of the standard ones, and the least height of anything pressed
    /// (a skin's `rows` and `target`).
    pub rows: f32,
    pub target: f32,
}

/// "#rrggbb" or "#rrggbbaa".
fn hex(s: &str) -> Option<Color32> {
    let s = s.strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some(Color32::from_rgb(v(0)?, v(2)?, v(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(v(0)?, v(2)?, v(4)?, v(6)?)),
        _ => None,
    }
}

impl Theme {
    pub fn load() -> Self {
        let f: ThemeFile = serde_json::from_str(THEME).unwrap_or_else(|e| {
            log::error!("modern UI theme.json: {e}");
            ThemeFile::default()
        });
        let colors: HashMap<String, Color32> =
            f.palette.iter().filter_map(|(k, v)| Some((k.clone(), hex(v)?))).collect();
        Self {
            colors,
            skin: Default::default(),
            ui: 16.0,
            title: 18.0,
            small: 14.5,
            pad: 1.0,
            radius: 6.0,
            line: 1.0,
            rows: 1.0,
            target: 0.0,
            finger: std::cell::Cell::new(false),
            corner: std::cell::Cell::new(0.0),
        }
    }

    /// The colours mods set, in place of the palette's.
    pub fn set_skin(&self, colours: HashMap<String, Color32>) {
        *self.skin.borrow_mut() = colours;
    }

    /// The sizes mods set (ui.skin.metric) in place of the standard ones: every size not named is the standard one
    /// again, and one out of its range is brought into it.
    pub fn set_metrics(&mut self, set: &HashMap<String, f32>) {
        for (name, standard, min, max) in METRICS {
            let v = set.get(name).map_or(standard, |v| v.clamp(min, max));
            match name {
                "text" => self.ui = v,
                "title" => self.title = v,
                "small" => self.small = v,
                "pad" => self.pad = v,
                "radius" => self.radius = v,
                "line" => self.line = v,
                "rows" => self.rows = v,
                _ => self.target = v,
            }
        }
    }

    /// The room between a window's frame and its contents (`pad` of the standard room).
    pub fn margin(&self) -> egui::Margin {
        self.padded(MARGIN)
    }

    /// `margin` for a window with a grip under its contents (the chat window).
    pub fn room_margin(&self) -> egui::Margin {
        let m = self.padded(ROOM_MARGIN);
        // More room under the chat window's contents on a round glass, for a skin that asks (corners.rs).
        egui::Margin { bottom: m.bottom + super::corners::margin(self.corner.get()), ..m }
    }

    fn padded(&self, m: egui::Margin) -> egui::Margin {
        let k = |v: i8| (v as f32 * self.pad).round() as i8;
        egui::Margin { left: k(m.left), right: k(m.right), top: k(m.top), bottom: k(m.bottom) }
    }

    /// A palette colour (theme.json "palette").
    pub fn color(&self, name: &str) -> Color32 {
        if let Some(c) = self.skin.borrow().get(name) {
            return *c;
        }
        self.colors.get(name).copied().unwrap_or(Color32::MAGENTA)
    }

    /// The radius of the screen's rounded corners the panels are to keep out of, in points: the screen's own for a
    /// skin that asks (`ui.skin.style("corners", "avoid")`), else 0.
    pub fn set_corner(&self, radius: f32) {
        self.corner.set(radius);
    }

    pub fn corner(&self) -> f32 {
        self.corner.get()
    }

    /// Whether a finger is what points now, as the client last saw (modern/mod.rs `ui`): a touch, and not a mouse
    /// since. Not a setting and not a skin's: it is what the pointer is.
    pub fn set_finger(&self, on: bool) {
        self.finger.set(on);
    }

    /// Whether a finger points: its drag scrolls a list as a wheel does, and its tap on a status icon shows what
    /// the icon is. The sizes are a separate matter, a skin's (`rows`, `target`).
    pub fn touch(&self) -> bool {
        self.finger.get()
    }

    /// A row's, button's or tab's height from the `h` its window was drawn for: `h` itself with no skin's `rows`
    /// or `target`. A thin row (a bar, a rule) is at most doubled by the target.
    pub fn row(&self, h: f32) -> f32 {
        (h * self.rows).max(self.target.min(h * 2.0))
    }

    /// A small control's height (a chip, a tab, a stepper's arrow) from its `h`: a skin's `target` at least, and no
    /// taller, so a strip of them does not grow as the rows do. `h` itself with none.
    pub fn control(&self, h: f32) -> f32 {
        h.max(self.target)
    }

    /// egui's zoom: the window's shorter side in pixels against 1080 times the size setting (percent), clamped to
    /// 0.4 .. 3. The shorter side is the height of any window wider than tall; a window taller than wide (a screen
    /// turned upright) goes by its width, so the interface keeps its size when the screen turns and its 1080-line
    /// design is not laid across a width narrower than that.
    /// egui multiplies in the monitor's scale, so a 200% panel draws the interface twice as large.
    pub fn zoom(&self, window: [u32; 2], scale: u32) -> f32 {
        // iOS (not retail): the interface is laid out in the screen's points (src/ios/window.rs).
        #[cfg(target_os = "ios")]
        return crate::ios::window::interface_zoom(window, scale);
        #[cfg(not(target_os = "ios"))]
        (window[0].min(window[1]) as f32 / 1080.0 * scale as f32 / 100.0).clamp(0.4, 3.0)
    }
}

#[derive(Deserialize)]
struct ManifestFile {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    size: [f32; 2],
    png_size: [f32; 2],
    #[serde(default)]
    nine_slice: Option<[f32; 4]>,
    atlas: AtlasRef,
}

#[derive(Deserialize)]
struct AtlasRef {
    file: String,
    rect: [u32; 4],
}

/// A sprite in its atlas: the UV rect, its logical size, nine-slice insets in logical pixels, atlas pixels per
/// logical pixel, and the atlas size.
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub tex: TextureId,
    pub uv: Rect,
    pub size: Vec2,
    pub margins: Option<[f32; 4]>,
    pub px: f32,
    pub atlas: Vec2,
}

/// A window frame for any size: its border on a separate texture (transparent inside), the interior's vertical
/// gradient (top to bottom), its logical size, corner insets and the interior's inset.
pub struct Frame {
    pub border: TextureHandle,
    /// The border is the game's own art (a skin's game window style): it and its ground are drawn a texture pixel to
    /// the classic interface's pixel (Modern::texel), the size the game draws them, where the pack's and a mod's own
    /// border are drawn to the modern interface's logical pixel.
    pub game: bool,
    /// A texture tiled over the interior in place of the gradient (a skin's game window style), a texture pixel a
    /// logical pixel, under a colour that goes from the first at the top to the second at the bottom.
    pub ground: Option<(TextureHandle, Vec2, Color32, Color32)>,
    pub gradient: Vec<Color32>,
    pub size: f32,
    pub corner: f32,
    pub inset: f32,
}

/// A mod's PNG (ui.skin): its texture key and pixels (width, height, RGBA).
pub type SkinImage = (String, Arc<(u32, u32, Vec<u8>)>);
/// A mod's frame: its name, border, interior's top and bottom colours, and its border's own side, corner and
/// inset in logical pixels (the pack's where it gives none).
#[derive(Clone, Default)]
pub struct SkinFrame {
    pub name: String,
    pub border: Option<SkinImage>,
    /// A tile for the interior and the colours over it at the top and bottom (theme::Frame's `ground`).
    pub ground: Option<(SkinImage, Color32, Color32)>,
    pub top: Option<Color32>,
    pub bottom: Option<Color32>,
    pub size: Option<f32>,
    pub corner: Option<f32>,
    pub inset: Option<f32>,
}
/// The mods' sprites and frames by name, and the textures they draw from.
type SkinArt = (HashMap<String, Sprite>, HashMap<String, std::rc::Rc<Frame>>, Vec<TextureHandle>);

/// The atlases on the GPU, the sprites by manifest id, the window frames by name.
pub struct Art {
    _textures: Vec<TextureHandle>,
    sprites: HashMap<String, Sprite>,
    frames: HashMap<String, std::rc::Rc<Frame>>,
    /// Sprites and frames mods set (ui.skin), with the textures they draw from.
    skin: std::cell::RefCell<SkinArt>,
}

fn decode(png: &[u8]) -> Option<([usize; 2], Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::Cursor::new(png));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0u8; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    (info.color_type == png::ColorType::Rgba).then_some(([info.width as usize, info.height as usize], buf))
}

/// A rect of an RGBA image.
fn crop(img: &([usize; 2], Vec<u8>), r: [u32; 4]) -> Vec<u8> {
    let [x, y, w, h] = r.map(|v| v as usize);
    let stride = img.0[0] * 4;
    (y..y + h).flat_map(|row| img.1[row * stride + x * 4..row * stride + (x + w) * 4].iter().copied()).collect()
}

/// A window frame for the game UI's pass (the retail windows' frames while Modern is on): the border image
/// (transparent inside), its corner as a share of its side, the interior's top and bottom colours, and the interior's
/// inset as a share of the side.
pub struct FrameImage {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    pub corner_uv: f32,
    pub top: [f32; 4],
    pub bottom: [f32; 4],
    pub inset: f32,
}

/// A line-drawn frame (borders.rs' styles) for the game UI's pass, which draws a frame as a border image stretched in
/// nine slices over a gradient: a square of 72 logical pixels at 2x with corners of 24, whose outer band of 8 holds
/// the `fill` and, on its edge, a line of `width` in `line` round corners of `radius`; inside the band it is clear,
/// where the pass fills the same colour. Not retail.
pub fn line_frame_image(fill: Color32, line: Color32, radius: f32, width: f32) -> FrameImage {
    const SIDE: usize = 144;
    const PX: f32 = 2.0;
    // The band's depth in pixels, a pixel past the inset so the pass's fill meets it with no seam.
    let (band, r, w) = (8.0 * PX + 1.0, radius.clamp(0.0, 16.0) * PX, width.clamp(0.0, 4.0) * PX);
    let half = SIDE as f32 / 2.0;
    let mut rgba = vec![0u8; SIDE * SIDE * 4];
    let (f, l) = (fill.to_srgba_unmultiplied(), line.to_srgba_unmultiplied());
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let deep = px.min(SIDE as f32 - px).min(py.min(SIDE as f32 - py));
            if deep > band && px.min(SIDE as f32 - px) > band && py.min(SIDE as f32 - py) > band {
                continue;
            }
            // The distance inside the rounded square's edge (negative outside it).
            let (qx, qy) = ((px - half).abs() - (half - r), (py - half).abs() - (half - r));
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
            let (cover, on_line) = ((0.5 - outside).clamp(0.0, 1.0), (w + 0.5 + outside).clamp(0.0, 1.0));
            if cover <= 0.0 {
                continue;
            }
            // The line over the fill, by the line's own alpha.
            let la = on_line * l[3] as f32 / 255.0;
            let k = (y * SIDE + x) * 4;
            for c in 0..3 {
                rgba[k + c] = (l[c] as f32 * la + f[c] as f32 * (1.0 - la)).round() as u8;
            }
            rgba[k + 3] = (cover * 255.0).round() as u8;
        }
    }
    let c = [f[0] as f32 / 255.0, f[1] as f32 / 255.0, f[2] as f32 / 255.0, 1.0];
    FrameImage { size: [SIDE, SIDE], rgba, corner_uv: 24.0 / 72.0, top: c, bottom: c, inset: 8.0 / 72.0 }
}

/// A skin's frame for the game UI's pass: its border's pixels with its geometry and colours, each the pack's
/// (`base`, `frame_image`'s) where the skin gives none.
pub fn skin_frame_image(
    base: Option<FrameImage>,
    f: &SkinFrame,
    pack_size: f32,
    pack_corner: f32,
) -> Option<FrameImage> {
    let rgb = |c: Color32| {
        let c = c.to_srgba_unmultiplied();
        [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]
    };
    let side = f.size.unwrap_or(pack_size).max(1.0);
    let mut out = match &f.border {
        Some((_, img)) => FrameImage {
            size: [img.0 as usize, img.1 as usize],
            rgba: img.2.clone(),
            corner_uv: 0.0,
            top: base.as_ref().map_or([0.0, 0.0, 0.0, 1.0], |b| b.top),
            bottom: base.as_ref().map_or([0.0, 0.0, 0.0, 1.0], |b| b.bottom),
            inset: base.as_ref().map_or(0.0, |b| b.inset),
        },
        None => base?,
    };
    out.corner_uv = f.corner.unwrap_or(pack_corner) / side;
    if let Some(i) = f.inset {
        out.inset = i / side;
    }
    // One colour given is both ends', as the panels' frames have it.
    match (f.top, f.bottom) {
        (None, None) => {}
        (a, b) => (out.top, out.bottom) = (rgb(a.or(b).unwrap_or_default()), rgb(b.or(a).unwrap_or_default())),
    }
    Some(out)
}

/// The frame `name` (window_normal ...) as Art::load builds it, without egui.
pub fn frame_image(name: &str) -> Option<FrameImage> {
    let m: ManifestFile = serde_json::from_str(MANIFEST).ok()?;
    let find = |id: &str| m.items.iter().find(|it| it.id == id);
    let bytes = |file: &str| ATLASES.iter().find(|(n, _)| *n == file).map(|(_, b)| *b);
    let (mask, it) = (find(FRAME_MASK)?, find(&format!("frames/{name}"))?);
    let alpha: Vec<u8> = crop(&decode(bytes(&mask.atlas.file)?)?, mask.atlas.rect).chunks(4).map(|p| p[3]).collect();
    let (w, h) = (it.atlas.rect[2] as usize, it.atlas.rect[3] as usize);
    let mut rgba = crop(&decode(bytes(&it.atlas.file)?)?, it.atlas.rect);
    let cx = w / 2;
    let inside: Vec<usize> =
        (0..h).filter(|&y| rgba[(y * w + cx) * 4 + 3] > 0 && alpha.get(y * w + cx) == Some(&0)).collect();
    let (&top, &bottom) = (inside.first()?, inside.last()?);
    let col = |y: usize| {
        let k = (y * w + cx) * 4;
        [rgba[k] as f32 / 255.0, rgba[k + 1] as f32 / 255.0, rgba[k + 2] as f32 / 255.0, 1.0]
    };
    let (ct, cb) = (col(top), col(bottom));
    for (p, a) in rgba.chunks_mut(4).zip(&alpha) {
        p[3] = *a;
    }
    let corner_uv = it.nine_slice.map_or(24.0, |n| n[0]) / it.size[0];
    Some(FrameImage { size: [w, h], rgba, corner_uv, top: ct, bottom: cb, inset: top as f32 / w as f32 })
}

/// A sprite's pixels (its atlas cell, 2x) by manifest id, without egui: for the game UI's pass (mods' HUD icons).
/// Each atlas is decoded once, on first use.
pub fn sprite_pixels(id: &str) -> Option<(u32, u32, Vec<u8>)> {
    type Decoded = std::sync::Mutex<HashMap<String, Arc<([usize; 2], Vec<u8>)>>>;
    static MANIFEST_ITEMS: std::sync::OnceLock<HashMap<String, AtlasRef>> = std::sync::OnceLock::new();
    static DECODED: std::sync::OnceLock<Decoded> = std::sync::OnceLock::new();
    let items = MANIFEST_ITEMS.get_or_init(|| {
        serde_json::from_str::<ManifestFile>(MANIFEST)
            .map(|m| m.items.into_iter().map(|it| (it.id, it.atlas)).collect())
            .unwrap_or_default()
    });
    let a = items.get(id)?;
    let img = {
        let mut decoded = DECODED.get_or_init(Default::default).lock().ok()?;
        match decoded.get(&a.file) {
            Some(img) => img.clone(),
            None => {
                let bytes = ATLASES.iter().find(|(n, _)| *n == a.file).map(|(_, b)| *b)?;
                let img = Arc::new(decode(bytes)?);
                decoded.insert(a.file.clone(), img.clone());
                img
            }
        }
    };
    Some((a.rect[2], a.rect[3], crop(&img, a.rect)))
}

impl Art {
    pub fn load(ctx: &Context) -> Self {
        let mut textures = Vec::new();
        let mut images: HashMap<&str, ([usize; 2], Vec<u8>)> = HashMap::new();
        let mut atlases: HashMap<&str, (TextureId, Vec2)> = HashMap::new();
        for (name, bytes) in ATLASES {
            let Some(img) = decode(bytes) else {
                log::error!("modern UI: {name} does not decode");
                continue;
            };
            let t = ctx.load_texture(
                format!("modern/{name}"),
                ColorImage::from_rgba_unmultiplied(img.0, &img.1),
                TextureOptions::LINEAR,
            );
            atlases.insert(name, (t.id(), vec2(img.0[0] as f32, img.0[1] as f32)));
            textures.push(t);
            images.insert(name, img);
        }
        let m: ManifestFile = serde_json::from_str(MANIFEST).unwrap_or_else(|e| {
            log::error!("modern UI manifest.json: {e}");
            ManifestFile { items: Vec::new() }
        });
        let mut sprites = HashMap::new();
        for it in &m.items {
            let Some(&(tex, at)) = atlases.get(it.atlas.file.as_str()) else { continue };
            let [x, y, w, h] = it.atlas.rect.map(|v| v as f32);
            let uv = Rect::from_min_max(pos2(x / at.x, y / at.y), pos2((x + w) / at.x, (y + h) / at.y));
            sprites.insert(
                it.id.clone(),
                Sprite {
                    tex,
                    uv,
                    size: vec2(it.size[0], it.size[1]),
                    margins: it.nine_slice,
                    px: it.png_size[0] / it.size[0],
                    atlas: at,
                },
            );
        }
        let mut frames = HashMap::new();
        let find = |id: &str| m.items.iter().find(|it| it.id == id);
        if let Some(mask) = find(FRAME_MASK).and_then(|it| Some((images.get(it.atlas.file.as_str())?, it))) {
            let alpha: Vec<u8> = crop(mask.0, mask.1.atlas.rect).chunks(4).map(|p| p[3]).collect();
            for name in FRAMES {
                let Some(it) = find(&format!("frames/{name}")) else { continue };
                let Some(img) = images.get(it.atlas.file.as_str()) else { continue };
                let (w, h) = (it.atlas.rect[2] as usize, it.atlas.rect[3] as usize);
                let mut rgba = crop(img, it.atlas.rect);
                // The interior: the centre column inside the border (its first and last pixels where the mask ends).
                let cx = w / 2;
                let inside: Vec<usize> =
                    (0..h).filter(|&y| rgba[(y * w + cx) * 4 + 3] > 0 && alpha[y * w + cx] == 0).collect();
                let (Some(&top), Some(&bottom)) = (inside.first(), inside.last()) else { continue };
                let gradient = (top..=bottom)
                    .map(|y| {
                        Color32::from_rgb(
                            rgba[(y * w + cx) * 4],
                            rgba[(y * w + cx) * 4 + 1],
                            rgba[(y * w + cx) * 4 + 2],
                        )
                    })
                    .collect();
                for (p, a) in rgba.chunks_mut(4).zip(&alpha) {
                    p[3] = *a;
                }
                let px = it.png_size[0] / it.size[0];
                let border = ctx.load_texture(
                    format!("modern/{name}"),
                    ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                    TextureOptions::LINEAR,
                );
                let corner = it.nine_slice.map_or(24.0, |n| n[0]);
                frames.insert(
                    name.to_string(),
                    std::rc::Rc::new(Frame {
                        border,
                        game: false,
                        ground: None,
                        gradient,
                        size: it.size[0],
                        corner,
                        inset: top as f32 / px,
                    }),
                );
            }
        }
        Self { _textures: textures, sprites, frames, skin: Default::default() }
    }

    pub fn sprite(&self, id: &str) -> Option<Sprite> {
        if let Some(s) = self.skin.borrow().0.get(id) {
            return Some(*s);
        }
        self.sprites.get(id).copied()
    }

    pub fn frame(&self, name: &str) -> Option<std::rc::Rc<Frame>> {
        if let Some(f) = self.skin.borrow().1.get(name) {
            return Some(f.clone());
        }
        self.frames.get(name).cloned()
    }

    /// Mods' sprites and frames (ui.skin) in place of the pack's: a sprite keeps the pack's logical size and insets
    /// (its PNG's pixels spread over them); a frame has the mod's border, interior colours and geometry (or the
    /// pack's where it gives none).
    /// `slices` are the sprites' own nine-slice insets where a mod gives them (the game's pieces are not cut as the
    /// pack's). A texture made from the game's art (its key starts with `game_key`) is drawn unfiltered.
    pub fn set_skin(
        &self,
        ctx: &Context,
        sprites: &[(String, SkinImage)],
        slices: &HashMap<String, [f32; 4]>,
        frames: &[SkinFrame],
        game_key: &str,
    ) {
        let mut textures = Vec::new();
        let mut load = |key: &str, img: &(u32, u32, Vec<u8>)| {
            let t = ctx.load_texture(
                key,
                ColorImage::from_rgba_unmultiplied([img.0 as usize, img.1 as usize], &img.2),
                if key.starts_with(game_key) { TextureOptions::NEAREST } else { TextureOptions::LINEAR },
            );
            textures.push(t.clone());
            t
        };
        let mut s = HashMap::new();
        for (name, (key, img)) in sprites {
            let Some(base) = self.sprites.get(name) else { continue };
            let t = load(key, img);
            let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            s.insert(
                name.clone(),
                Sprite {
                    tex: t.id(),
                    uv: full,
                    px: img.0 as f32 / base.size.x.max(1.0),
                    atlas: vec2(img.0 as f32, img.1 as f32),
                    margins: slices.get(name).copied().or(base.margins),
                    ..*base
                },
            );
        }
        let mut f = HashMap::new();
        for SkinFrame { name, border, ground, top, bottom, size, corner, inset } in frames {
            let Some(base) = self.frames.get(name) else { continue };
            let game = border.as_ref().is_some_and(|(key, _)| key.starts_with(game_key));
            let border = match border {
                Some((key, img)) => load(key, img),
                None => base.border.clone(),
            };
            let (a, b) =
                (top.unwrap_or(base.gradient[0]), bottom.unwrap_or(*base.gradient.last().unwrap_or(&base.gradient[0])));
            let gradient = if top.is_none() && bottom.is_none() {
                base.gradient.clone()
            } else {
                (0..16).map(|i| a.lerp_to_gamma(b, i as f32 / 15.0)).collect()
            };
            f.insert(
                name.clone(),
                std::rc::Rc::new(Frame {
                    border,
                    game,
                    ground: ground
                        .as_ref()
                        .map(|((key, img), a, b)| (load(key, img), vec2(img.0 as f32, img.1 as f32), *a, *b)),
                    gradient,
                    size: size.unwrap_or(base.size),
                    corner: corner.unwrap_or(base.corner),
                    inset: inset.unwrap_or(base.inset),
                }),
            );
        }
        *self.skin.borrow_mut() = (s, f, textures);
    }
}

fn manifest() -> &'static ManifestFile {
    static M: std::sync::OnceLock<ManifestFile> = std::sync::OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST).unwrap_or(ManifestFile { items: Vec::new() }))
}

/// The pack's sprites by name with their logical sizes (the frames are `pack_frames`), for mods.
pub fn pack_sprites() -> &'static std::collections::BTreeMap<String, [f32; 2]> {
    static S: std::sync::OnceLock<std::collections::BTreeMap<String, [f32; 2]>> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        manifest().items.iter().filter(|it| !it.id.starts_with("frames/")).map(|it| (it.id.clone(), it.size)).collect()
    })
}

/// The palette's colour names.
pub fn pack_colours() -> &'static Vec<String> {
    static C: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let f: ThemeFile = serde_json::from_str(THEME).unwrap_or_default();
        let mut names: Vec<String> = f.palette.keys().cloned().collect();
        names.sort();
        names
    })
}

/// The window frames: name, logical size and corner.
pub fn pack_frames() -> &'static Vec<(String, f32, f32)> {
    static F: std::sync::OnceLock<Vec<(String, f32, f32)>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        FRAMES
            .iter()
            .filter_map(|n| {
                manifest()
                    .items
                    .iter()
                    .find(|it| it.id == format!("frames/{n}"))
                    .map(|it| (n.to_string(), it.size[0], it.nine_slice.map_or(24.0, |s| s[0])))
            })
            .collect()
    })
}

/// A bundled font's bytes by name ("Inter-BoldItalic" ...).
pub fn font(name: &str) -> Option<&'static [u8]> {
    FONTS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// System fonts with Japanese (game text, Japanese players' chat) and their face index, tried in order *(ours: none of
/// the bundled faces has kana or kanji)*.
const CJK: [(&str, u32); 14] = [
    ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/noto-cjk/NotoSansCJKjp-Regular.otf", 0),
    ("/usr/share/fonts/adobe-source-han-sans/SourceHanSansJP-Regular.otf", 0),
    ("/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf", 0),
    ("/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc", 0),
    ("C:\\Windows\\Fonts\\YuGothM.ttc", 0),
    ("C:\\Windows\\Fonts\\meiryo.ttc", 0),
    ("C:\\Windows\\Fonts\\msgothic.ttc", 0),
    // macOS: Hiragino Sans (Japanese) before Hiragino Sans GB, a Chinese face without JIS row 2's symbols: the
    // game's U+266A (a line ending in a music note) drew as a missing glyph with GB alone.
    ("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", 0),
    ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
    // iOS (the ios branch): Hiragino Sans W3 is the fifth face of this collection (iOS 27.2's; the faces before
    // it are the system's own interface faces). Without it no face had kana, kanji or U+266A on a phone.
    ("/System/Library/Fonts/Core/HiraginoKakuGothic.ttc", 4),
];

/// The first of `CJK` present, read once.
fn cjk_font() -> Option<Arc<FontData>> {
    static FONT: std::sync::OnceLock<Option<Arc<FontData>>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let (path, index) = CJK.iter().find(|(p, _)| std::path::Path::new(p).is_file())?;
        let bytes = std::fs::read(path).map_err(|e| log::warn!("CJK font {path}: {e}")).ok()?;
        log::info!("modern UI: Japanese glyphs from {path}");
        let mut f = FontData::from_owned(bytes);
        f.index = *index;
        Some(Arc::new(f))
    })
    .clone()
}

/// The faces a skin may replace (ui.skin.font), not retail: the slot's name and the bundled face it stands for.
/// `body` is egui's Proportional, `strong` titles and names (STRONG), `label` the bars' labels and the party's names
/// (LABEL), `name` names out of the zone (NAME), `mono` logs (Monospace).
pub const FONT_SLOTS: [(&str, &str); 5] = [
    ("body", "FiraSans-Regular"),
    ("strong", "FiraSans-SemiBold"),
    ("label", "Inter-BoldItalic"),
    ("name", "Inter-SemiBold"),
    ("mono", "JetBrainsMono-Regular"),
];

/// The bundled fonts: Fira Sans for the interface (egui's Proportional), Fira Sans SemiBold for titles (STRONG), Inter
/// Bold Italic for the bars' labels and the party's names (LABEL), Inter SemiBold for names out of the zone (NAME),
/// JetBrains Mono for logs (Monospace); egui's fonts stay behind them for missing glyphs, then a system Japanese
/// font (`CJK`).
pub fn install_fonts(ctx: &Context) {
    install_fonts_with(ctx, &HashMap::new());
}

/// `install_fonts` with other faces in some slots (`FONT_SLOTS`): a skin's (ui.skin.font), or `modern-shot --font`'s
/// for comparing typefaces. The bundled face of a replaced slot stays behind it for the glyphs the new one lacks.
pub fn install_fonts_with(ctx: &Context, faces: &HashMap<String, Arc<Vec<u8>>>) {
    let mut defs = FontDefinitions::default();
    for (name, bytes) in FONTS {
        defs.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }
    let mut fallbacks = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let cjk = cjk_font().map(|f| defs.font_data.insert("cjk".into(), f)).is_some();
    if cjk {
        fallbacks.push("cjk".into());
    }
    // A slot's faces: the skin's first when it has one, then the bundled one.
    let mut slot = |name: &str| -> Vec<String> {
        let bundled = FONT_SLOTS.iter().find(|s| s.0 == name).map_or("FiraSans-Regular", |s| s.1);
        let mut v = Vec::new();
        if let Some(bytes) = faces.get(name) {
            let key = format!("skin-{name}");
            defs.font_data.insert(key.clone(), Arc::new(FontData::from_owned(bytes.to_vec())));
            v.push(key);
        }
        v.push(bundled.to_string());
        v
    };
    let (body, strong, label, name, mono) = (slot("body"), slot("strong"), slot("label"), slot("name"), slot("mono"));
    let with = |first: Vec<String>| -> Vec<String> { first.into_iter().chain(fallbacks.iter().cloned()).collect() };
    defs.families.insert(FontFamily::Proportional, with(body));
    defs.families.insert(FontFamily::Name(STRONG.into()), with(strong));
    defs.families.insert(FontFamily::Name(NAME.into()), with(name));
    defs.families.insert(FontFamily::Name(LABEL.into()), with(label));
    let egui_mono = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    defs.families.insert(
        FontFamily::Monospace,
        mono.into_iter().chain(egui_mono).chain(cjk.then(|| "cjk".to_string())).collect(),
    );
    ctx.set_fonts(defs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_and_manifest_parse() {
        let t = Theme::load();
        for c in ["charcoal", "surface", "bronze", "gold", "focus", "hp", "mp", "tp", "text", "muted"] {
            assert_ne!(t.color(c), Color32::MAGENTA, "{c}");
        }
        let m: ManifestFile = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(m.items.len(), 1257);
        assert!(m.items.iter().all(|it| ATLASES.iter().any(|(n, _)| *n == it.atlas.file)));
        for (_, bytes) in ATLASES {
            assert!(decode(bytes).is_some());
        }
        for f in FRAMES.iter().map(|f| format!("frames/{f}")).chain([FRAME_MASK.to_string()]) {
            assert!(m.items.iter().any(|it| it.id == f && it.nine_slice == Some([24.0; 4])), "{f}");
        }
    }

    /// The standard sizes are the windows' own; a skin's rows and target make them a finger tall, and a thin row (a
    /// bar, a rule) is at most doubled.
    #[test]
    fn metrics_size_rows() {
        let mut t = Theme::load();
        for h in [8.0, 28.0, 34.0, 60.0] {
            assert_eq!(t.row(h), h);
            assert_eq!(t.control(h), h);
        }
        t.set_metrics(&HashMap::from([("rows".into(), 1.5), ("target".into(), 44.0)]));
        assert_eq!(t.row(28.0), 44.0);
        assert_eq!(t.row(34.0), 51.0);
        assert_eq!(t.row(60.0), 90.0);
        assert_eq!(t.row(8.0), 16.0);
        assert_eq!(t.control(20.0), 44.0);
        assert_eq!(t.control(52.0), 52.0);
        t.set_metrics(&HashMap::from([("rows".into(), 0.75)]));
        assert_eq!((t.row(28.0), t.control(20.0)), (21.0, 20.0));
        t.set_metrics(&HashMap::from([("rows".into(), 0.75), ("target".into(), 44.0)]));
        assert_eq!((t.row(28.0), t.row(60.0)), (44.0, 45.0));
        t.set_metrics(&HashMap::new());
        assert_eq!(t.row(28.0), 28.0);
    }

    /// A window wider than tall is zoomed by its height, as before; one turned upright by its width, so both
    /// ways of holding a screen give the same size.
    #[test]
    fn zoom_goes_by_the_shorter_side() {
        let t = Theme::load();
        assert_eq!(t.zoom([1920, 1080], 100), 1.0);
        assert_eq!(t.zoom([3840, 2160], 60), 1.2);
        assert_eq!(t.zoom([2670, 1878], 100), t.zoom([1878, 2670], 100));
        assert_eq!(t.zoom([1080, 1920], 100), 1.0);
    }

    /// Every colour the interface asks for by name is in the palette: a name that is not draws magenta, and a mod
    /// could not set it.
    #[test]
    fn every_named_colour_is_in_the_palette() {
        let t = Theme::load();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/client/modern");
        let mut seen = 0;
        for f in std::fs::read_dir(dir).unwrap() {
            let path = f.unwrap().path();
            let src = std::fs::read_to_string(&path).unwrap();
            for part in src.split(".color(\"").skip(1) {
                let Some(name) = part.split('"').next() else { continue };
                assert!(t.colors.contains_key(name), "{}: no palette colour {name:?}", path.display());
                seen += 1;
            }
        }
        assert!(seen > 500, "{seen} named colours found");
    }

    /// A skin's sizes take the standard ones' place, kept in their ranges, and give them back.
    #[test]
    fn metrics_set_and_give_back() {
        let mut t = Theme::load();
        assert_eq!((t.ui, t.title, t.small, t.margin().left), (16.0, 18.0, 14.5, 22));
        t.set_metrics(&HashMap::from([("text".into(), 14.0), ("pad".into(), 0.5), ("small".into(), 99.0)]));
        assert_eq!((t.ui, t.title, t.small), (14.0, 18.0, 36.0));
        assert_eq!((t.margin().left, t.margin().top, t.room_margin().bottom), (11, 8, 13));
        t.set_metrics(&HashMap::new());
        assert_eq!((t.ui, t.small, t.margin().bottom, t.room_margin().bottom), (16.0, 14.5, 18, 26));
    }

    /// A line-drawn frame for the retail windows: its corner is clear outside the radius, its edge the line, its
    /// band the fill, its middle clear for the pass's own fill.
    #[test]
    fn line_frame_is_a_band_round_a_clear_middle() {
        let (fill, line) = (Color32::from_rgb(20, 33, 44), Color32::from_rgb(184, 139, 73));
        let f = line_frame_image(fill, line, 6.0, 1.0);
        let at = |x: usize, y: usize| -> [u8; 4] { f.rgba[(y * 144 + x) * 4..][..4].try_into().unwrap() };
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(72, 0), [184, 139, 73, 255]);
        assert_eq!(at(72, 8), [20, 33, 44, 255]);
        assert_eq!(at(72, 72)[3], 0);
        assert_eq!(at(10, 10), [20, 33, 44, 255]);
        assert_eq!(
            (f.corner_uv, f.inset, f.top),
            (24.0 / 72.0, 8.0 / 72.0, [20.0 / 255.0, 33.0 / 255.0, 44.0 / 255.0, 1.0])
        );
    }

    /// A skin's frame for the retail windows keeps what it does not name: a colour alone leaves the pack's border.
    #[test]
    fn skin_frame_image_keeps_the_packs() {
        let base = || frame_image("window_normal");
        let red = Color32::from_rgb(200, 0, 0);
        let f = SkinFrame { name: "window_normal".into(), top: Some(red), ..Default::default() };
        let out = skin_frame_image(base(), &f, 80.0, 24.0).unwrap();
        let b = base().unwrap();
        assert_eq!((out.size, out.corner_uv, out.inset), (b.size, b.corner_uv, b.inset));
        assert_eq!((out.top, out.bottom), ([200.0 / 255.0, 0.0, 0.0, 1.0], [200.0 / 255.0, 0.0, 0.0, 1.0]));
        let img = std::sync::Arc::new((32u32, 32u32, vec![255u8; 32 * 32 * 4]));
        let f = SkinFrame {
            name: "window_normal".into(),
            border: Some(("k".into(), img)),
            size: Some(32.0),
            corner: Some(8.0),
            inset: Some(2.0),
            ..Default::default()
        };
        let out = skin_frame_image(base(), &f, 80.0, 24.0).unwrap();
        assert_eq!((out.size, out.corner_uv, out.inset, out.top), ([32, 32], 0.25, 2.0 / 32.0, b.top));
    }

    /// The game UI's copy of a sprite is its 2x atlas cell.
    #[test]
    fn sprite_pixels_cut_the_cell() {
        let (w, h, rgba) = sprite_pixels("status/s2").unwrap();
        assert_eq!((w, h, rgba.len()), (128, 128, 128 * 128 * 4));
        assert!(rgba.chunks(4).any(|p| p[3] > 0));
        assert!(sprite_pixels("status/none").is_none());
    }
}
