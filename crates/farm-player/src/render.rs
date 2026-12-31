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
pub const NATIVE_ZOOM: f64 = 0.5;

/// The tiles of a whole scene redrawn in one frame when the scene has more: the picture of a
/// larger scene is kept between frames ([`SceneCanvas`]) and redrawn a part at a time, so a
/// frame of the largest scene (512 tiles a side) costs what a frame of a 100×100 one does.
pub const WHOLE_SCENE_TILES_PER_FRAME: usize = 10_000;

/// The fewest and the most rows of tiles in a strip of a [`SceneCanvas`].
const CANVAS_STRIP_ROWS: (f64, f64) = (4.0, 64.0);

/// How far around the camera's target, in world pixels (left and right, above, below), a
/// [`SceneCanvas`] is redrawn every frame: the player, what they carry and do, the pops over
/// them and the tiles they can change.
const CANVAS_FOCUS: (f64, f64, f64) = (96.0, 128.0, 96.0);

/// A tile's side in world pixels ([`crate::session::TILE_SIZE`]).
const TILE: f64 = crate::session::TILE_SIZE;

/// What a [`SceneCanvas`] is a picture of. Another key is another picture, drawn whole at once:
/// another scene, another zoom, another day (crops grew, the calendar moved on).
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasKey {
    pub scene: String,
    /// The scene in world pixels.
    pub world: (f64, f64),
    /// Canvas pixels per world pixel.
    pub zoom: f64,
    pub day: u32,
    /// What fills the canvas outside the scene.
    pub background: Color,
}

/// A part of a [`SceneCanvas`]: where it is on the canvas, and the world it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasCell {
    /// Left, top, width and height on the canvas, in pixels.
    pub rect: (u32, u32, u32, u32),
    /// The world rectangle those pixels show: the camera its snapshot is built and drawn for.
    pub camera: SnapshotCamera,
}

/// The picture of a whole large scene at the frame's scale, kept between frames. Each frame
/// redraws what is around the camera's target and the player, so the player moves and works
/// without delay, and the next strip of a round down the whole picture, so everything else
/// (walking NPCs, growing crops, the light of the day) follows within a round: half a second
/// for the largest scene. A new picture ([`CanvasKey`]) is drawn whole.
///
/// A strip is as wide as the scene: a snapshot's rows start at the scene's left edge
/// (`farm_render::TileWindow`), so a part of a row would pay for all that is left of it.
#[derive(Debug)]
struct SceneCanvas {
    key: CanvasKey,
    pixmap: Pixmap,
    /// A strip's height in canvas pixels.
    strip: u32,
    /// How many strips the picture has.
    strips: u32,
    /// The next strip of the round.
    next: u32,
    /// What the last frame redrew around ([`SceneCanvas::due`]).
    focus: Vec<(f64, f64)>,
}

impl SceneCanvas {
    /// A picture for `key` whose strips have about `tiles_per_frame` tiles each.
    fn new(key: CanvasKey, tiles_per_frame: usize) -> Self {
        let side = |world: f64| ((world * key.zoom).ceil() as u32).max(1);
        let mut pixmap = new_pixmap(side(key.world.0), side(key.world.1));
        pixmap.fill(skia_color(key.background));
        // The rows a strip's snapshot builds are its own and three around them.
        let columns = (key.world.0 / TILE).ceil() + 3.0;
        let rows = ((tiles_per_frame as f64 / columns).floor() - 3.0).clamp(CANVAS_STRIP_ROWS.0, CANVAS_STRIP_ROWS.1);
        let strip = ((rows * TILE * key.zoom).floor() as u32).max(2);
        let strips = pixmap.height().div_ceil(strip);
        Self { key, pixmap, strip, strips, next: 0, focus: Vec::new() }
    }

    fn count(&self) -> u32 {
        self.strips
    }

    fn cell(&self, index: u32) -> CanvasCell {
        let y = index * self.strip;
        let (width, height) = (self.pixmap.width(), self.strip.min(self.pixmap.height() - y));
        let world = |pixels: u32| f64::from(pixels) / self.key.zoom;
        CanvasCell {
            rect: (0, y, width, height),
            camera: SnapshotCamera { x: 0.0, y: world(y), width: world(width), height: world(height) },
        }
    }

    /// The tiles a cell's snapshot builds: its own and the margin around them.
    fn tiles(cell: &CanvasCell) -> usize {
        let side = |world: f64| (world / TILE).ceil() as usize + 3;
        side(cell.camera.width) * side(cell.camera.height)
    }

    /// The part of the canvas within reach of `focus` (world pixels): a cell of its own, a few
    /// tiles a side, whatever the round's cells are. `None` when it is off the canvas.
    fn around(&self, focus: (f64, f64)) -> Option<CanvasCell> {
        let zoom = self.key.zoom;
        let (reach_x, reach_up, reach_down) = CANVAS_FOCUS;
        let first = |world: f64, limit: u32| ((world * zoom).floor().max(0.0) as u32).min(limit);
        let last = |world: f64, limit: u32| ((world * zoom).ceil().max(0.0) as u32).min(limit);
        let (x0, x1) = (first(focus.0 - reach_x, self.pixmap.width()), last(focus.0 + reach_x, self.pixmap.width()));
        let (y0, y1) =
            (first(focus.1 - reach_up, self.pixmap.height()), last(focus.1 + reach_down, self.pixmap.height()));
        if x0 >= x1 || y0 >= y1 {
            return None;
        }
        let world = |pixels: u32| f64::from(pixels) / zoom;
        Some(CanvasCell {
            rect: (x0, y0, x1 - x0, y1 - y0),
            camera: SnapshotCamera { x: world(x0), y: world(y0), width: world(x1 - x0), height: world(y1 - y0) },
        })
    }

    /// The cells to redraw this frame: the next strips of the round, as many as `budget` tiles
    /// hold (one at least, so the round goes on), then what is around each `focus` (world
    /// pixels: where the camera looks, where the player stands) and around the last frame's,
    /// which the player may have left in one step (a door, a cutscene's cut).
    fn due(&mut self, focus: &[(f64, f64)], budget: usize) -> Vec<CanvasCell> {
        let count = self.count();
        let mut cells = Vec::new();
        let mut tiles: usize = 0;
        for _ in 0..count {
            let cell = self.cell(self.next);
            let more = tiles.saturating_add(Self::tiles(&cell));
            if !cells.is_empty() && more > budget {
                break;
            }
            self.next = (self.next + 1) % count;
            tiles = more;
            cells.push(cell);
        }
        let left: Vec<(f64, f64)> = self.focus.iter().copied().filter(|old| !focus.contains(old)).collect();
        for point in left.iter().chain(focus) {
            if let Some(cell) = self.around(*point) {
                if !cells.contains(&cell) {
                    cells.push(cell);
                }
            }
        }
        self.focus = focus.to_vec();
        cells
    }
}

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
    /// The picture of a whole large scene, while one is shown ([`FrameRenderer::canvas_cells`]).
    canvas: Option<SceneCanvas>,
    /// A canvas cell while it is drawn.
    cell: Pixmap,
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
            canvas: None,
            cell: new_pixmap(1, 1),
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

    /// Starts a frame of a whole large scene ([`SceneCanvas`]): returns the cells of its picture
    /// to redraw now, each with [`FrameRenderer::draw_canvas_cell`], before
    /// [`FrameRenderer::draw_canvas`] shows the picture. A picture with another `key` than the
    /// last frame's is new: every cell is due. Otherwise the next strips of the round, as many
    /// as `tiles_per_frame` tiles hold, and what is around each `focus` (world pixels: the
    /// camera's target, the player).
    pub fn canvas_cells(&mut self, key: CanvasKey, focus: &[(f64, f64)], tiles_per_frame: usize) -> Vec<CanvasCell> {
        match self.canvas.as_mut() {
            Some(canvas) if canvas.key == key => canvas.due(focus, tiles_per_frame),
            _ => {
                let canvas = self.canvas.insert(SceneCanvas::new(key, tiles_per_frame));
                canvas.focus = focus.to_vec();
                (0..canvas.count()).map(|index| canvas.cell(index)).collect()
            }
        }
    }

    /// Draws `snapshot` (built for `cell`'s camera) into its cell of the scene's picture.
    pub fn draw_canvas_cell(&mut self, snapshot: &mut WorldSnapshot, cell: &CanvasCell) {
        let Some(canvas) = self.canvas.as_mut() else { return };
        let (x, y, width, height) = cell.rect;
        if width == 0 || height == 0 || x + width > canvas.pixmap.width() || y + height > canvas.pixmap.height() {
            return;
        }
        if self.cell.width() != width || self.cell.height() != height {
            self.cell = new_pixmap(width, height);
        }
        self.cell.fill(skia_color(canvas.key.background));
        snapshot.camera = Some(cell.camera);
        let zoom = canvas.key.zoom as f32;
        self.world.render_into(snapshot, &mut self.cell.as_mut(), Transform::from_scale(zoom, zoom));
        let (row_bytes, stride) = (width as usize * 4, canvas.pixmap.width() as usize * 4);
        let target = canvas.pixmap.data_mut();
        for (row, line) in self.cell.data().chunks_exact(row_bytes).enumerate() {
            let start = (y as usize + row) * stride + x as usize * 4;
            target[start..start + row_bytes].copy_from_slice(line);
        }
    }

    /// Shows the scene's picture in the frame where `view` puts the scene, under `tints`
    /// (the UI's backdrops, as [`FrameRenderer::draw_world`] blends them).
    pub fn draw_canvas(&mut self, view: &WorldView, tints: &[(Color, Color)]) {
        let Some(canvas) = self.canvas.as_ref() else { return };
        // The picture stays as it is for the next frame: the tints go on a copy.
        if self.native.width() != canvas.pixmap.width() || self.native.height() != canvas.pixmap.height() {
            self.native = new_pixmap(canvas.pixmap.width(), canvas.pixmap.height());
        }
        self.native.data_mut().copy_from_slice(canvas.pixmap.data());
        let zoom = canvas.key.zoom;
        let world = canvas.key.world;
        let upscale =
            Upscale { zoom: 1.0, view: (world.0 * zoom, world.1 * zoom), fraction: (0.0, 0.0), ..view.upscale() };
        let frame_height = self.frame.height();
        for (top, bottom) in tints {
            tint_rows(&mut self.native, *top, *bottom, |row| upscale.tint_position(row, frame_height));
        }
        self.upscale(&upscale);
    }

    /// Lets the scene's picture go: the next whole large scene is drawn anew.
    pub fn drop_canvas(&mut self) {
        self.canvas = None;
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

    /// What the largest scene (512 tiles a side) is a picture of, whole in a 640-pixel square:
    /// 1.25 pixels a tile.
    fn largest_key() -> CanvasKey {
        let world = 512.0 * TILE + 24.0;
        CanvasKey {
            scene: "scene-farm".into(),
            world: (world, world),
            zoom: 640.0 / world,
            day: 1,
            background: Color::BLACK,
        }
    }

    fn largest_canvas() -> SceneCanvas {
        SceneCanvas::new(largest_key(), WHOLE_SCENE_TILES_PER_FRAME)
    }

    #[test]
    fn a_canvas_s_strips_tile_it_and_show_their_part_of_the_world() {
        let canvas = largest_canvas();
        assert_eq!((canvas.pixmap.width(), canvas.pixmap.height()), (640, 640));
        // Sixteen rows of tiles a strip, the scene's whole width: a frame's tiles.
        assert_eq!((canvas.strip, canvas.count()), (19, 34));
        let mut covered = vec![0u8; 640 * 640];
        for index in 0..canvas.count() {
            let cell = canvas.cell(index);
            let (x, y, width, height) = cell.rect;
            assert!(x == 0 && width == 640 && height > 0);
            for row in y..y + height {
                for column in x..x + width {
                    covered[(row * 640 + column) as usize] += 1;
                }
            }
            // The camera is the world under those pixels, so every strip draws at one scale.
            let zoom = canvas.key.zoom;
            assert!(cell.camera.x == 0.0 && (cell.camera.y * zoom - f64::from(y)).abs() < 1e-9);
            assert!((cell.camera.width * zoom - 640.0).abs() < 1e-9);
            assert!((cell.camera.height * zoom - f64::from(height)).abs() < 1e-9);
            assert!(SceneCanvas::tiles(&cell) <= WHOLE_SCENE_TILES_PER_FRAME, "{}", SceneCanvas::tiles(&cell));
        }
        assert!(covered.iter().all(|count| *count == 1), "every pixel is in exactly one strip");
        // A narrower scene has taller strips, within bounds; any budget leaves a strip its rows.
        let narrow = CanvasKey { world: (160.0 * TILE + 24.0, 512.0 * TILE + 24.0), ..largest_key() };
        let canvas = SceneCanvas::new(narrow.clone(), WHOLE_SCENE_TILES_PER_FRAME);
        assert_eq!(canvas.strip, (57.0 * TILE * narrow.zoom) as u32);
        assert_eq!(SceneCanvas::new(narrow.clone(), usize::MAX).strip, (64.0 * TILE * narrow.zoom) as u32);
        assert_eq!(SceneCanvas::new(narrow.clone(), 1).strip, (4.0 * TILE * narrow.zoom) as u32);
    }

    #[test]
    fn a_frame_redraws_the_next_strip_of_the_round_and_what_is_around_the_player() {
        let mut canvas = largest_canvas();
        let count = canvas.count() as usize;
        // The player stands in the middle of the scene, tile (256, 256).
        let player = (12.0 + 256.0 * TILE + 16.0, 12.0 + 256.0 * TILE + 16.0);
        let around = canvas.around(player).unwrap();
        // A few tiles a side, with the player's tile inside.
        assert!(SceneCanvas::tiles(&around) < 150, "{around:?}");
        assert!(around.camera.x < player.0 - 64.0 && around.camera.x + around.camera.width > player.0 + 64.0);
        assert!(around.camera.y < player.1 - 96.0 && around.camera.y + around.camera.height > player.1 + 64.0);

        let mut seen = std::collections::BTreeSet::new();
        let mut frames = 0;
        while seen.len() < count {
            let due = canvas.due(&[player], WHOLE_SCENE_TILES_PER_FRAME);
            frames += 1;
            // What is around the player is in every frame.
            assert!(due.contains(&around), "frame {frames} redraws the player's surroundings");
            // A frame stays within its tiles: the round's next strip, and the surroundings.
            let tiles: usize = due.iter().map(SceneCanvas::tiles).sum();
            assert!(tiles <= WHOLE_SCENE_TILES_PER_FRAME + 150, "{tiles} tiles in frame {frames}");
            assert_eq!(due.len(), 2, "the round goes on in frame {frames}");
            seen.extend(due.iter().filter(|cell| **cell != around).map(|cell| cell.rect.1));
            assert!(frames <= count, "the round ends");
        }
        // Every strip had its turn within a round: about half a second at 60 frames a second.
        assert_eq!(frames, 34);

        // A step far away (a door, a cutscene's cut): where the player was is redrawn too, once.
        let elsewhere = (12.0 + 40.0 * TILE, 12.0 + 400.0 * TILE);
        let due = canvas.due(&[elsewhere], WHOLE_SCENE_TILES_PER_FRAME);
        assert!(due.contains(&around) && due.contains(&canvas.around(elsewhere).unwrap()));
        assert!(!canvas.due(&[elsewhere], WHOLE_SCENE_TILES_PER_FRAME).contains(&around));
        // A small budget still moves the round on, a strip a frame; a huge one draws everything.
        assert_eq!(canvas.due(&[elsewhere], 1).len(), 2);
        assert_eq!(canvas.due(&[elsewhere], usize::MAX).len(), count + 1);
        // A focus off the scene is nothing to draw.
        assert_eq!(canvas.around((-5000.0, 100.0)), None);
        assert_eq!(canvas.due(&[(1e9, 1e9)], 1).len(), 2, "the round's strip and where the player was");
    }

    #[test]
    fn another_picture_is_drawn_whole() {
        let mut renderer = FrameRenderer::new(Arc::new(AssetTable::default()));
        let key = largest_key();
        let focus = [(100.0, 100.0)];
        let focus = focus.as_slice();
        assert_eq!(renderer.canvas_cells(key.clone(), focus, WHOLE_SCENE_TILES_PER_FRAME).len(), 34);
        assert_eq!(renderer.canvas_cells(key.clone(), focus, WHOLE_SCENE_TILES_PER_FRAME).len(), 2);
        // The next day, another zoom, another scene: each is a new picture.
        for other in [
            CanvasKey { day: 2, ..key.clone() },
            CanvasKey { zoom: key.zoom * 0.5, ..key.clone() },
            CanvasKey { scene: "scene-town".into(), ..key.clone() },
        ] {
            let cells = renderer.canvas_cells(other.clone(), focus, WHOLE_SCENE_TILES_PER_FRAME);
            let all = SceneCanvas::new(other, WHOLE_SCENE_TILES_PER_FRAME).count() as usize;
            assert_eq!(cells.len(), all);
        }
        // Let go, the same picture is drawn whole again.
        renderer.canvas_cells(key.clone(), focus, WHOLE_SCENE_TILES_PER_FRAME);
        renderer.drop_canvas();
        assert_eq!(renderer.canvas_cells(key, focus, WHOLE_SCENE_TILES_PER_FRAME).len(), 34);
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
