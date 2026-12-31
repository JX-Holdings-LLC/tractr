//! Frame composition: the world at its native pixel-art resolution, scaled up with nearest
//! neighbour (whole numbers when integer scaling is on, else fitted), letterboxed, then the UI
//! rasterized at full resolution on top so text stays crisp.
//!
//! The camera follows the player smoothly: the world is rendered one pixel larger than the view
//! from the camera's whole-pixel position, and the upscale starts at the fractional remainder.

use farm_cart::AssetTable;
use farm_render::compose::{self, Upscale};
use farm_render::tiny_skia::{self, FilterQuality, Pixmap, PixmapPaint, Transform};
use farm_render::{
    compute_camera, Color, DrawList, ImageStore, Rasterizer, SnapshotCamera, WorldRenderer, WorldSnapshot,
};
use std::sync::Arc;

/// World pixels of the preferred view (20×13 tiles of 32 px, the editor's viewport).
pub const PREFERRED_VIEW: (f64, f64) = (20.0 * 32.0, 13.0 * 32.0);

/// How the world maps onto the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldView {
    /// Device pixels per world pixel.
    pub zoom: f64,
    /// Camera viewport in world pixels (never larger than the world).
    pub camera: SnapshotCamera,
    /// Where the viewport's top-left lands in the frame (device pixels; letterboxing).
    pub origin: (f64, f64),
}

impl WorldView {
    /// The upscale of a native world rendered from this view's camera rounded down to whole
    /// pixels ([`FrameRenderer::draw_world`]).
    pub fn upscale(&self) -> Upscale {
        let camera = self.camera;
        Upscale {
            zoom: self.zoom,
            view: (camera.width, camera.height),
            origin: self.origin,
            fraction: (camera.x - camera.x.floor(), camera.y - camera.y.floor()),
        }
    }
}

/// Blends a vertical gradient over every row of `pixmap`; `position` maps a row to 0 (top
/// colour) … 1 (bottom colour).
fn tint_rows(pixmap: &mut Pixmap, top: Color, bottom: Color, position: impl Fn(usize) -> f32) {
    let width = pixmap.width() as usize;
    for (row, line) in pixmap.data_mut().chunks_exact_mut(width * 4).enumerate() {
        let Some(source) = compose::tint_source(top, bottom, position(row)) else { continue };
        let inverse = 255 - source[3];
        for pixel in line.chunks_exact_mut(4) {
            for (d, s) in pixel.iter_mut().zip(source) {
                *d = (s + (u32::from(*d) * inverse + 127) / 255).min(255) as u8;
            }
        }
    }
}

/// How the world is scaled into the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// Whole steps (crisp pixels), nearest the zoom that gives the preferred view's area. The
    /// camera follows the player through a scene larger than the view.
    Integer,
    /// Any zoom: the preferred view's area fills the frame; the camera follows the player.
    Fit,
    /// The whole scene inside the frame, whatever its size and the frame's shape: nothing is
    /// cut off and nothing scrolls. A host asks for it
    /// ([`HostView::fit_view`](crate::player::HostView)): the editor's Play Mode, where a
    /// creator wants to see the scene they made, and `--whole-scene` screenshots.
    Whole,
}

impl Scaling {
    /// The scaling of a frame: the player's own setting, unless the host fits the view.
    pub fn of(integer: bool, fit_view: bool) -> Self {
        match (fit_view, integer) {
            (true, _) => Scaling::Whole,
            (false, true) => Scaling::Integer,
            (false, false) => Scaling::Fit,
        }
    }
}

/// [`Scaling::Whole`] takes a whole step when it gives at least this share of the largest zoom
/// that fits: crisp pixels for a slightly smaller picture.
const CRISP_SHARE: f64 = 0.85;

/// The bounds of [`Scaling::Whole`]'s zoom: the largest scene (512 tiles a side) still fits a
/// small frame, and a scene of one tile does not fill the screen with a few pixels.
const WHOLE_ZOOM: (f64, f64) = (1.0 / 64.0, 8.0);

/// Below this zoom the world is rasterized at the frame's scale instead of at its native size:
/// a native picture of a large scene would have many times the frame's pixels. Only
/// [`Scaling::Whole`] goes below it.
const NATIVE_ZOOM: f64 = 0.5;

/// The zoom for a frame showing a `world` (pixels): about the preferred view's area, in whole
/// steps for [`Scaling::Integer`]; for [`Scaling::Whole`], the largest zoom that keeps the
/// world inside the frame.
pub fn zoom_for(width: u32, height: u32, scaling: Scaling, world: (f64, f64)) -> f64 {
    let (w, h) = (f64::from(width), f64::from(height));
    let raw = ((w * h) / (PREFERRED_VIEW.0 * PREFERRED_VIEW.1)).sqrt();
    match scaling {
        Scaling::Integer => (raw + 0.5).floor().max(1.0),
        Scaling::Fit => raw.max(0.5),
        Scaling::Whole => {
            let zoom = (w / world.0.max(1.0)).min(h / world.1.max(1.0));
            let whole = zoom.floor();
            if whole >= 1.0 && whole >= zoom * CRISP_SHARE {
                whole.min(WHOLE_ZOOM.1)
            } else {
                zoom.clamp(WHOLE_ZOOM.0, WHOLE_ZOOM.1)
            }
        }
    }
}

/// The view of a `world` (pixels) for a frame, following `target` (world pixels).
pub fn world_view(width: u32, height: u32, scaling: Scaling, world: (f64, f64), target: (f64, f64)) -> WorldView {
    let zoom = zoom_for(width, height, scaling, world);
    let (w, h) = (f64::from(width), f64::from(height));
    let view = (world.0.min(w / zoom), world.1.min(h / zoom));
    let camera = compute_camera(target.0, target.1, world.0, world.1, view.0, view.1);
    let origin = (((w - view.0 * zoom) / 2.0).floor(), ((h - view.1 * zoom) / 2.0).floor());
    WorldView { zoom, camera, origin }
}

/// [`world_view`] for a frame whose interface leaves the rows `band.0..band.1` clear of its bars
/// (device pixels): [`Scaling::Whole`] fits the scene between them, so none of it lies under a
/// bar. The other scalings draw the world under the interface, as a game does, and so does a
/// band too thin to hold a picture.
pub fn world_view_between(
    width: u32,
    height: u32,
    band: Option<(f64, f64)>,
    scaling: Scaling,
    world: (f64, f64),
    target: (f64, f64),
) -> WorldView {
    let h = f64::from(height);
    let rows = band.filter(|_| scaling == Scaling::Whole).map(|(top, bottom)| {
        let top = if top.is_finite() { top.clamp(0.0, h).ceil() } else { 0.0 };
        let bottom = if bottom.is_finite() { bottom.clamp(top, h).floor() } else { h };
        (top, bottom)
    });
    match rows {
        Some((top, bottom)) if bottom - top >= h * 0.4 => {
            let inner = world_view(width, (bottom - top) as u32, scaling, world, target);
            WorldView { origin: (inner.origin.0, inner.origin.1 + top), ..inner }
        }
        _ => world_view(width, height, scaling, world, target),
    }
}

fn resolver(assets: Arc<AssetTable>) -> impl Fn(&str) -> Option<Vec<u8>> + Send + 'static {
    move |source: &str| assets.resolve(source).map(|asset| asset.data.clone())
}

/// Owns the pixels of the frame and every cache between frames.
pub struct FrameRenderer {
    pub world: WorldRenderer,
    /// Images the UI draws (item art, save thumbnails).
    pub ui_images: ImageStore,
    ui_raster: Rasterizer,
    frame: Pixmap,
    native: Pixmap,
    columns: Vec<usize>,
}

impl std::fmt::Debug for FrameRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameRenderer")
            .field("frame", &(self.frame.width(), self.frame.height()))
            .field("native", &(self.native.width(), self.native.height()))
            .finish_non_exhaustive()
    }
}

fn new_pixmap(width: u32, height: u32) -> Pixmap {
    Pixmap::new(width.max(1), height.max(1)).unwrap_or_else(|| Pixmap::new(1, 1).expect("1×1 pixmap"))
}

fn skia_color(color: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(color.r, color.g, color.b, color.a)
}

impl FrameRenderer {
    /// A renderer resolving `asset:<id>` images through a cartridge's asset table.
    pub fn new(assets: Arc<AssetTable>) -> Self {
        let mut world = WorldRenderer::new();
        world.images.set_resolver(resolver(Arc::clone(&assets)));
        let mut ui_images = ImageStore::default();
        ui_images.set_resolver(resolver(assets));
        Self {
            world,
            ui_images,
            ui_raster: Rasterizer::new(),
            frame: new_pixmap(1, 1),
            native: new_pixmap(1, 1),
            columns: Vec::new(),
        }
    }

    /// The last composed frame (premultiplied RGBA).
    pub fn frame(&self) -> &Pixmap {
        &self.frame
    }

    /// Starts a frame of `width`×`height` filled with `background`.
    pub fn begin(&mut self, width: u32, height: u32, background: Color) {
        let (width, height) = (width.max(1), height.max(1));
        if self.frame.width() != width || self.frame.height() != height {
            self.frame = new_pixmap(width, height);
        }
        self.frame.fill(skia_color(background));
    }

    /// Points `snapshot`'s camera at the native world of `view` (the camera rounded down to whole
    /// pixels, one pixel larger for smooth scrolling) and returns its size.
    fn native_camera(snapshot: &mut WorldSnapshot, view: &WorldView) -> (u32, u32) {
        let camera = view.camera;
        let native_w = (camera.width.ceil() as u32 + 1).max(1);
        let native_h = (camera.height.ceil() as u32 + 1).max(1);
        snapshot.camera = Some(SnapshotCamera {
            x: camera.x.floor(),
            y: camera.y.floor(),
            width: f64::from(native_w),
            height: f64::from(native_h),
        });
        (native_w, native_h)
    }

    /// Renders `snapshot` (its camera set from `view`) at native resolution and scales it into the
    /// frame. `background` fills the world pixmap first (outside the scene). `tints` are vertical
    /// gradients (top, bottom colour) over the frame's height, blended into the world before it is
    /// scaled up (the UI's backdrops).
    pub fn draw_world(
        &mut self,
        snapshot: &mut WorldSnapshot,
        view: &WorldView,
        background: Color,
        tints: &[(Color, Color)],
    ) {
        let (native_w, native_h) = Self::native_camera(snapshot, view);
        // A whole large scene: drawn at the frame's scale, then copied as it is.
        let scale = if view.zoom < NATIVE_ZOOM { view.zoom } else { 1.0 };
        let scaled = |native: u32| ((f64::from(native) * scale).ceil() as u32).max(1);
        let (native_w, native_h) = (scaled(native_w), scaled(native_h));
        if self.native.width() != native_w || self.native.height() != native_h {
            self.native = new_pixmap(native_w, native_h);
        }
        self.native.fill(skia_color(background));
        let base = if scale < 1.0 { Transform::from_scale(scale as f32, scale as f32) } else { Transform::identity() };
        self.world.render_into(snapshot, &mut self.native.as_mut(), base);
        let mut upscale = view.upscale();
        if scale < 1.0 {
            // The picture is already the frame's size: one pixel of it per frame pixel.
            let (width, height) = (upscale.view.0 * scale, upscale.view.1 * scale);
            upscale = Upscale { zoom: 1.0, view: (width, height), fraction: (0.0, 0.0), ..upscale };
        }
        let frame_height = self.frame.height();
        for (top, bottom) in tints {
            tint_rows(&mut self.native, *top, *bottom, |row| upscale.tint_position(row, frame_height));
        }
        self.upscale(&upscale);
    }

    /// What [`FrameRenderer::draw_world`] rasterizes, for another renderer: sets `snapshot`'s
    /// camera the same way and returns the world's draw list (its images are in
    /// [`FrameRenderer::world`]) and native size.
    pub fn world_list(&mut self, snapshot: &mut WorldSnapshot, view: &WorldView) -> (DrawList, u32, u32) {
        let (native_w, native_h) = Self::native_camera(snapshot, view);
        (self.world.draw_list(snapshot), native_w, native_h)
    }

    /// Nearest-neighbour blit of the native world into the frame's viewport rectangle.
    fn upscale(&mut self, upscale: &Upscale) {
        let (x0, y0, dest_w, dest_h) = upscale.destination(self.frame.width(), self.frame.height());
        let frame_w = self.frame.width() as usize;
        let (native_w, native_h) = (self.native.width() as usize, self.native.height() as usize);
        self.columns.clear();
        self.columns.extend((0..dest_w).map(|x| upscale.source_column(x, native_w) * 4));
        let source = self.native.data();
        let frame_stride = frame_w * 4;
        let data = self.frame.data_mut();
        let mut previous: Option<(usize, usize)> = None; // (source row, frame row start)
        for y in 0..dest_h {
            let row_start = (y0 + y) * frame_stride + x0 * 4;
            let source_row = upscale.source_row(y, native_h);
            if let Some((last_row, last_start)) = previous {
                if last_row == source_row {
                    data.copy_within(last_start..last_start + dest_w * 4, row_start);
                    continue;
                }
            }
            let source_line = &source[source_row * native_w * 4..(source_row + 1) * native_w * 4];
            let target = &mut data[row_start..row_start + dest_w * 4];
            for (out, &column) in target.chunks_exact_mut(4).zip(&self.columns) {
                out.copy_from_slice(&source_line[column..column + 4]);
            }
            previous = Some((source_row, row_start));
        }
    }

    /// Rasterizes the UI draw list onto the frame.
    pub fn draw_ui(&mut self, list: &DrawList) {
        self.ui_raster.render(list, &self.ui_images, &mut self.frame.as_mut(), Transform::identity());
    }

    /// A PNG thumbnail of `snapshot` (camera as set) scaled to fit `max_width`×`max_height`.
    pub fn thumbnail(
        &mut self,
        snapshot: &WorldSnapshot,
        max_width: u32,
        max_height: u32,
        background: Color,
    ) -> Vec<u8> {
        let (width, height) = snapshot.pixel_size(1.0);
        let mut native = new_pixmap(width, height);
        native.fill(skia_color(background));
        self.world.render_into(snapshot, &mut native.as_mut(), Transform::identity());
        let scale = (f64::from(max_width) / f64::from(width)).min(f64::from(max_height) / f64::from(height)).min(1.0);
        let (thumb_w, thumb_h) =
            ((f64::from(width) * scale).floor() as u32, (f64::from(height) * scale).floor() as u32);
        let mut thumb = new_pixmap(thumb_w, thumb_h);
        let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        thumb.draw_pixmap(0, 0, native.as_ref(), &paint, Transform::from_scale(scale as f32, scale as f32), None);
        farm_render::encode_png(&thumb)
    }
}

/// The screen a host shows when the game cannot go on (a failed load, an engine failure): a
/// `title`, then `lines` wrapped to the frame, on a plain background. It needs nothing of the
/// game, so it works when the player itself is gone. Exported games have no console, so this is
/// where a player learns what happened and where the crash log is.
pub fn error_screen(width: u32, height: u32, title: &str, lines: &[String]) -> Pixmap {
    use farm_render::text;
    use farm_render::FontId;
    let (width, height) = (width.max(1), height.max(1));
    let scale = ((width as f32 / 1280.0).min(height as f32 / 800.0)).clamp(0.6, 3.0);
    let margin = 48.0 * scale;
    let max_width = (width as f32 - margin * 2.0).max(40.0);
    let (title_size, body_size) = (28.0 * scale, 16.0 * scale);
    let mut list = DrawList::new();
    let mut y = margin + text::font(FontId::Bold).ascent(title_size);
    let title_color = Color::rgb(0xf6, 0xe7, 0xc8);
    for line in text::wrap(FontId::Bold, title_size, title, max_width) {
        list.text(line, margin, y, FontId::Bold, title_size, title_color);
        y += text::font(FontId::Bold).line_height(title_size);
    }
    y += body_size;
    let body_color = Color::rgb(0xe4, 0xdc, 0xd0);
    let line_height = text::font(FontId::Regular).line_height(body_size);
    for paragraph in lines {
        for line in text::wrap(FontId::Regular, body_size, paragraph, max_width) {
            list.text(line, margin, y, FontId::Regular, body_size, body_color);
            y += line_height;
        }
        y += line_height * 0.5;
    }
    let mut pixmap = new_pixmap(width, height);
    pixmap.fill(skia_color(Color::rgb(0x2a, 0x22, 0x1c)));
    Rasterizer::new().render(&list, &ImageStore::default(), &mut pixmap.as_mut(), Transform::identity());
    pixmap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_error_screen_draws_its_text() {
        let lines = vec!["The game stopped: boom".to_owned(), "Crash log: /tmp/crash-1-2.log".to_owned()];
        let pixmap = error_screen(640, 400, "Something went wrong", &lines);
        assert_eq!((pixmap.width(), pixmap.height()), (640, 400));
        let background = pixmap.pixel(0, 0).unwrap();
        let drawn = pixmap.pixels().iter().filter(|pixel| **pixel != background).count();
        assert!(drawn > 500, "text was drawn ({drawn} pixels)");
        // Tiny or empty frames do not panic.
        assert_eq!(error_screen(0, 0, "", &[]).width(), 1);
    }

    /// A world larger than any view here.
    const LARGE: (f64, f64) = (2000.0, 2000.0);
    /// The Starter Farm: 16×12 tiles of 32 px and its 12 px border.
    const STARTER: (f64, f64) = (536.0, 408.0);

    #[test]
    fn zoom_follows_the_frame_area() {
        assert_eq!(zoom_for(1280, 800, Scaling::Integer, LARGE), 2.0);
        assert_eq!(zoom_for(1920, 1080, Scaling::Integer, LARGE), 3.0);
        assert_eq!(zoom_for(320, 200, Scaling::Integer, LARGE), 1.0);
        assert!((zoom_for(1280, 800, Scaling::Fit, LARGE) - 1.96).abs() < 0.01);
        // The world's size changes neither: an exported game zooms as it always did.
        assert_eq!(zoom_for(1280, 800, Scaling::Integer, STARTER), 2.0);
        assert!((zoom_for(1280, 800, Scaling::Fit, STARTER) - 1.96).abs() < 0.01);
    }

    #[test]
    fn a_fitted_view_shows_the_whole_scene() {
        assert_eq!(Scaling::of(true, true), Scaling::Whole);
        assert_eq!(Scaling::of(false, true), Scaling::Whole);
        assert_eq!(Scaling::of(true, false), Scaling::Integer);
        assert_eq!(Scaling::of(false, false), Scaling::Fit);
        // The editor's play surface in its default window: wide and short. Whole steps would
        // show 9 of the farm's 12 rows (zoom 2) or a small picture (zoom 1).
        let view = world_view(1248, 590, Scaling::Whole, STARTER, (268.0, 300.0));
        assert!((view.zoom - 590.0 / 408.0).abs() < 1e-9, "the farm's height fills the frame ({})", view.zoom);
        assert_eq!((view.camera.width, view.camera.height), STARTER);
        assert_eq!((view.camera.x, view.camera.y), (0.0, 0.0));
        assert_eq!(world_view(1248, 590, Scaling::Integer, STARTER, (268.0, 300.0)).camera.height, 295.0);
        // A whole step close below the largest zoom is taken: crisp pixels on a large window.
        assert_eq!(zoom_for(1888, 870, Scaling::Whole, STARTER), 2.0);
        assert_eq!(world_view(1888, 870, Scaling::Whole, STARTER, (0.0, 0.0)).camera.height, 408.0);
    }

    #[test]
    fn a_fitted_view_shows_a_large_scene_whole_too() {
        // Wherever the player stands, the camera is the scene: nothing scrolls.
        for target in [(0.0, 0.0), (1000.0, 1000.0), (1999.0, 10.0)] {
            let view = world_view(1248, 590, Scaling::Whole, LARGE, target);
            assert!((view.zoom - 590.0 / 2000.0).abs() < 1e-9);
            assert_eq!(
                (view.camera.x, view.camera.y, view.camera.width, view.camera.height),
                (0.0, 0.0, 2000.0, 2000.0)
            );
            // Centred: the scene's height fills the frame, its width leaves a border each side.
            assert_eq!(view.origin, (329.0, 0.0));
        }
        // The largest scene a project can hold (512 tiles a side) in a small frame, and a scene
        // of one tile in a huge one, stay within the zoom's bounds.
        let largest = 512.0 * 32.0 + 24.0;
        let view = world_view(720, 480, Scaling::Whole, (largest, largest), (0.0, 0.0));
        assert_eq!((view.camera.width, view.camera.height), (largest, largest));
        assert!(view.zoom >= WHOLE_ZOOM.0 && view.zoom * largest <= 480.0 + 1e-9);
        assert_eq!(zoom_for(4000, 4000, Scaling::Whole, (56.0, 56.0)), 8.0);
    }

    #[test]
    fn a_fitted_view_sits_between_the_interface_s_bars() {
        // A HUD bar down to row 45 and a hint row from row 550: the farm fits in the 505 between.
        let view = world_view_between(1248, 590, Some((44.5, 550.2)), Scaling::Whole, STARTER, (0.0, 0.0));
        assert!((view.zoom - 505.0 / 408.0).abs() < 1e-9);
        assert_eq!(view.camera.height, 408.0);
        assert_eq!(view.origin.1, 45.0);
        assert!(view.origin.1 + view.camera.height * view.zoom <= 550.0 + 1e-9);
        // A game's own zoom draws under its interface, and a band with no room is not used.
        let full = world_view(1248, 590, Scaling::Integer, STARTER, (0.0, 0.0));
        assert_eq!(world_view_between(1248, 590, Some((44.5, 550.2)), Scaling::Integer, STARTER, (0.0, 0.0)), full);
        let whole = world_view(1248, 590, Scaling::Whole, STARTER, (0.0, 0.0));
        assert_eq!(world_view_between(1248, 590, Some((300.0, 320.0)), Scaling::Whole, STARTER, (0.0, 0.0)), whole);
        assert_eq!(world_view_between(1248, 590, None, Scaling::Whole, STARTER, (0.0, 0.0)), whole);
        assert_eq!(world_view_between(1248, 590, Some((f64::NAN, 9e9)), Scaling::Whole, STARTER, (0.0, 0.0)), whole);
    }

    #[test]
    fn a_large_scene_is_drawn_at_the_frame_s_scale() {
        // 60×60 tiles in a 600×300 frame: the native picture would be 1944 px a side.
        let world = (60.0 * 32.0 + 24.0, 60.0 * 32.0 + 24.0);
        let view = world_view(600, 300, Scaling::Whole, world, (0.0, 0.0));
        assert!(view.zoom < NATIVE_ZOOM);
        let mut renderer = FrameRenderer::new(Arc::new(AssetTable::default()));
        renderer.begin(600, 300, Color::BLACK);
        let mut snapshot =
            WorldSnapshot { width: 60, height: 60, tile_size: 32.0, padding: 12.0, ..Default::default() };
        renderer.draw_world(&mut snapshot, &view, Color::rgb(10, 200, 30), &[]);
        assert!(renderer.native.width() <= 302 && renderer.native.height() <= 302, "{:?}", renderer);
        // The scene's square sits in the middle of the frame, the letterbox beside it.
        let pixel = |x: u32, y: u32| {
            let color = renderer.frame.pixel(x, y).unwrap();
            (color.red(), color.green(), color.blue())
        };
        assert_eq!(pixel(10, 150), (0, 0, 0));
        assert_eq!(pixel(590, 150), (0, 0, 0));
        for (x, y) in [(300, 2), (152, 297), (447, 297), (300, 150)] {
            assert_ne!(pixel(x, y), (0, 0, 0), "the scene covers ({x}, {y})");
        }
    }

    #[test]
    fn small_worlds_are_letterboxed_and_large_ones_follow_the_target() {
        let small = world_view(1280, 800, Scaling::Integer, (344.0, 280.0), (100.0, 100.0));
        assert_eq!((small.camera.width, small.camera.height), (344.0, 280.0));
        assert_eq!((small.camera.x, small.camera.y), (0.0, 0.0));
        assert_eq!(small.origin, (296.0, 120.0));
        let large = world_view(1280, 800, Scaling::Integer, (2000.0, 2000.0), (1000.0, 1000.0));
        assert_eq!((large.camera.width, large.camera.height), (640.0, 400.0));
        assert_eq!((large.camera.x, large.camera.y), (680.0, 800.0));
        assert_eq!(large.origin, (0.0, 0.0));
    }

    #[test]
    fn upscale_replicates_pixels() {
        let mut renderer = FrameRenderer::new(Arc::new(AssetTable::default()));
        renderer.begin(8, 4, Color::BLACK);
        renderer.native = new_pixmap(5, 3);
        for (index, pixel) in renderer.native.data_mut().chunks_exact_mut(4).enumerate() {
            pixel.copy_from_slice(&[index as u8, 0, 0, 255]);
        }
        let view = WorldView {
            zoom: 2.0,
            camera: SnapshotCamera { x: 0.0, y: 0.0, width: 4.0, height: 2.0 },
            origin: (0.0, 0.0),
        };
        renderer.upscale(&view.upscale());
        let red: Vec<u8> = renderer.frame.data().chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(red[..8], [0, 0, 1, 1, 2, 2, 3, 3]);
        assert_eq!(red[8..16], [0, 0, 1, 1, 2, 2, 3, 3]);
        assert_eq!(red[16..24], [5, 5, 6, 6, 7, 7, 8, 8]);
        // Half a world pixel of camera offset shifts the sampling by one device pixel.
        renderer.upscale(&Upscale { fraction: (0.5, 0.0), ..view.upscale() });
        let red: Vec<u8> = renderer.frame.data().chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(red[..8], [0, 1, 1, 2, 2, 3, 3, 4]);
    }
}
