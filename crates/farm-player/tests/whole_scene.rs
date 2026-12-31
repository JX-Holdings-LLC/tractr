//! A host's whole-scene view (`HostView::fit_view`, the editor's Play Mode): the scene is in the
//! frame whole, between the HUD's bars, whatever the frame's shape; without it the game keeps
//! its own zoom and following camera. A scene too large to draw anew every frame is shown from
//! a picture kept between frames: the same picture, a part at a time.

mod common;

use common::{key_down, key_up, Stores, FRAME};
use farm_player::session::{PADDING, TILE_SIZE};
use farm_player::{HostView, Player, PlayerMode};
use farm_render::tiny_skia::Pixmap;
use farm_sim::world::tiles::create_empty_tile;
use farm_sim::GameProject;

/// The editor's play surface in its default window: far wider than it is tall.
const SURFACE: (u32, u32) = (1248, 590);
/// The Starter Farm in world pixels: 16×12 tiles of 32 px and its 12 px border.
const FARM: (f64, f64) = (536.0, 408.0);

fn playing(fit_view: bool) -> Player {
    let stores = Stores::new();
    let mut player = Player::from_project(common::starter(), stores.options(PlayerMode::Embedded)).unwrap();
    player.set_host_view(HostView { fit_view, ..HostView::default() });
    player
}

/// A frame of the moment the game is at (no time passes).
fn frame(player: &mut Player) -> Pixmap {
    player.frame(0.0, &[], SURFACE.0, SURFACE.1).unwrap().pixels.clone()
}

/// The first and last column of the frame's middle row that the scene covers: the columns
/// beside it are the letterbox, the colour of the frame's left edge.
fn scene_columns(pixmap: &Pixmap) -> (u32, u32) {
    let row = SURFACE.1 / 2;
    let letterbox = pixmap.pixel(0, row).unwrap();
    let covered: Vec<u32> = (0..SURFACE.0).filter(|x| pixmap.pixel(*x, row).unwrap() != letterbox).collect();
    (*covered.first().expect("a scene"), *covered.last().expect("a scene"))
}

#[test]
fn the_whole_farm_is_in_a_wide_short_frame_between_the_hud_s_bars() {
    let mut whole = playing(true);
    let first = frame(&mut whole);
    // The first frame already has the scene where the bars leave room: nothing jumps after it.
    assert_eq!(first.data(), frame(&mut whole).data(), "the view is settled from the first frame");

    let (left, right) = scene_columns(&first);
    let width = f64::from(right - left + 1);
    let height = width * FARM.1 / FARM.0;
    // All 12 rows are in view with room left for the HUD's bar above and the hint row below
    // (whole steps would show 9 rows at zoom 2, or a small picture at zoom 1)…
    assert!(height <= f64::from(SURFACE.1) - 60.0, "the farm's height ({height}) leaves the bars their room");
    assert!(height >= f64::from(SURFACE.1) * 0.75, "the farm uses the room there is ({height})");
    // …and it is centred, with the letterbox on both sides.
    assert!(left > 100 && (i64::from(left) - i64::from(SURFACE.0 - 1 - right)).abs() <= 2, "centred: {left}..{right}");
}

#[test]
fn without_the_whole_scene_the_game_keeps_its_own_view() {
    let mut game = playing(false);
    let game_frame = frame(&mut game);
    // The game's own zoom is 2 at this size: the farm is 1072 pixels wide, so 295 of its 408
    // rows are in the frame and the camera follows the player through the rest.
    let (left, right) = scene_columns(&game_frame);
    assert_eq!(f64::from(right - left + 1), FARM.0 * 2.0);

    // Switching at run time is all a host does: the same player, the other view.
    let mut switched = playing(true);
    assert_ne!(frame(&mut switched).data(), game_frame.data());
    switched.set_host_view(HostView { fit_view: false, ..HostView::default() });
    assert_eq!(frame(&mut switched).data(), game_frame.data());
}

/// The Starter Farm with its farm grown to `side` tiles a side: grass, with soil, paths and
/// water scattered over it, so every part of the picture is its own.
fn grown(side: usize) -> GameProject {
    let mut project = common::starter();
    let scene_id = project.player.scene_id.clone();
    let scene = project.scenes.iter_mut().find(|scene| scene.id == scene_id).unwrap();
    scene.width = side as i32;
    scene.height = side as i32;
    scene.tiles = (0..side)
        .map(|y| {
            (0..side)
                .map(|x| {
                    let terrain = match (x * 7 + y * 13) % 23 {
                        0 => "soil",
                        5 => "path",
                        11 if x > 20 || y > 20 => "water",
                        _ => "grass",
                    };
                    create_empty_tile(x as i32, y as i32, terrain)
                })
                .collect()
        })
        .collect();
    project
}

/// The side of [`grown`] scenes here: 25,600 tiles, more than a frame draws.
const SIDE: usize = 160;

/// A whole-scene player of a [`grown`] scene; `tiles_per_frame` as
/// [`Player::set_whole_scene_tiles_per_frame`] takes it.
fn large(tiles_per_frame: Option<usize>) -> Player {
    let stores = Stores::new();
    let mut player = Player::from_project(grown(SIDE), stores.options(PlayerMode::Embedded)).unwrap();
    player.set_host_view(HostView { fit_view: true, ..HostView::default() });
    if let Some(tiles) = tiles_per_frame {
        player.set_whole_scene_tiles_per_frame(tiles);
    }
    player
}

/// The share of two frames' pixels that differ.
fn difference(a: &Pixmap, b: &Pixmap) -> f64 {
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    let different = a.pixels().iter().zip(b.pixels()).filter(|(a, b)| a != b).count();
    different as f64 / a.pixels().len() as f64
}

/// Two frames differ by no more than the odd pixel on a tile's edge (a cell's own camera
/// rounds a position its own way once in thousands).
fn same(a: &Pixmap, b: &Pixmap) -> bool {
    difference(a, b) < 0.002
}

/// The player's box in the frame: a tile and a half around where they stand.
fn player_box(player: &Player) -> (u32, u32, u32, u32) {
    let view = player.world_view().expect("a world is shown");
    let state = player.state().unwrap();
    let world = |position| PADDING + farm_sim::units::position_to_tiles(position) * TILE_SIZE;
    let (x, y) = (world(state.player.x), world(state.player.y));
    let frame = |world: f64, camera: f64, origin: f64| origin + (world - camera) * view.zoom;
    let reach = TILE_SIZE * 1.5;
    let left = frame(x - reach, view.camera.x, view.origin.0).floor().max(0.0) as u32;
    let top = frame(y - reach * 1.5, view.camera.y, view.origin.1).floor().max(0.0) as u32;
    let right = (frame(x + reach, view.camera.x, view.origin.0).ceil() as u32).min(SURFACE.0);
    let bottom = (frame(y + reach, view.camera.y, view.origin.1).ceil() as u32).min(SURFACE.1);
    (left, top, right, bottom)
}

fn pixels_in(pixmap: &Pixmap, (left, top, right, bottom): (u32, u32, u32, u32)) -> Vec<[u8; 4]> {
    (top..bottom)
        .flat_map(|y| (left..right).map(move |x| (x, y)))
        .map(|(x, y)| {
            let pixel = pixmap.pixel(x, y).unwrap();
            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
        })
        .collect()
}

#[test]
fn a_large_scene_s_kept_picture_is_the_picture_drawn_whole() {
    // One player draws the scene a part at a time, the other whole every frame.
    let (mut kept, mut whole) = (large(None), large(Some(usize::MAX)));
    let (first, reference) = (frame(&mut kept), frame(&mut whole));
    // The scene is in the frame whole and small: 160 tiles in 590 rows less the HUD's bars.
    let view = kept.world_view().unwrap();
    assert!(view.zoom < 0.12 && view.zoom > 0.08, "zoom {}", view.zoom);
    assert_eq!(
        (view.camera.width, view.camera.height),
        (SIDE as f64 * TILE_SIZE + 24.0, SIDE as f64 * TILE_SIZE + 24.0)
    );
    assert_eq!(whole.world_view(), Some(view));
    // A new picture is drawn whole at once: the first frame is already the scene.
    assert!(same(&first, &reference), "{} of the first frame differs", difference(&first, &reference));

    // Something changes far from the player: a pond in the far corner. Drawn whole it is there
    // in the next frame; the kept picture has it within a round of its cells.
    let dig = |player: &mut Player| {
        let mut state = player.state().unwrap().clone();
        let scene_id = state.player.scene_id.clone();
        let scene = state.world.scenes.iter_mut().find(|scene| scene.id == scene_id).unwrap();
        for y in 130..150 {
            for x in 130..150 {
                scene.tiles[y][x] = create_empty_tile(x as i32, y as i32, "water");
            }
        }
        player.replace_state(state).unwrap();
    };
    dig(&mut kept);
    dig(&mut whole);
    let with_pond = frame(&mut whole);
    assert!(!same(&with_pond, &reference), "the pond shows");
    let mut frames = 0;
    loop {
        let picture = frame(&mut kept);
        frames += 1;
        if same(&picture, &with_pond) {
            break;
        }
        assert!(
            frames < 12,
            "the pond is in the kept picture within a round ({} differs)",
            difference(&picture, &with_pond)
        );
    }
    assert!(frames > 1, "a frame draws a part of the scene, not all of it");
}

#[test]
fn the_player_moves_at_once_in_a_large_scene_s_kept_picture() {
    let (mut kept, mut whole) = (large(None), large(Some(usize::MAX)));
    frame(&mut kept);
    frame(&mut whole);
    let start = player_box(&kept);
    let before = pixels_in(kept.frame(0.0, &[], SURFACE.0, SURFACE.1).unwrap().pixels, start);

    // Walk right for a second: in every frame, the player is where the game has them.
    for step in 0..60 {
        let events = if step == 0 { vec![key_down("d")] } else { Vec::new() };
        let a = kept.frame(FRAME, &events, SURFACE.0, SURFACE.1).unwrap().pixels.clone();
        let b = whole.frame(FRAME, &events, SURFACE.0, SURFACE.1).unwrap().pixels.clone();
        let around = player_box(&kept);
        assert_eq!(around, player_box(&whole));
        assert_eq!(pixels_in(&a, around), pixels_in(&b, around), "the player's surroundings in frame {step}");
    }
    let stop = [key_up("d")];
    kept.frame(FRAME, &stop, SURFACE.0, SURFACE.1).unwrap();
    whole.frame(FRAME, &stop, SURFACE.0, SURFACE.1).unwrap();
    let end = player_box(&kept);
    assert!(end.0 > start.0 + 4, "the player walked: {start:?} to {end:?}");
    // Where they started is as it was before they stood there... and after a round with the
    // game at rest, so is everything: nothing of the walk is left behind in the picture.
    let mut picture = frame(&mut kept);
    for _ in 0..12 {
        picture = frame(&mut kept);
    }
    let reference = frame(&mut whole);
    assert!(same(&picture, &reference), "{} differs after a round", difference(&picture, &reference));
    assert_ne!(pixels_in(&picture, start), before, "the player left the tile they started on");
}

#[test]
fn a_scene_within_a_frame_s_tiles_is_drawn_whole_every_frame() {
    // 90×90 tiles: small in the frame, but no more than a frame draws. No picture is kept.
    let stores = Stores::new();
    let mut player = Player::from_project(grown(90), stores.options(PlayerMode::Embedded)).unwrap();
    player.set_host_view(HostView { fit_view: true, ..HostView::default() });
    let first = frame(&mut player);
    assert!(player.world_view().unwrap().zoom < 0.25);
    let mut state = player.state().unwrap().clone();
    let scene_id = state.player.scene_id.clone();
    let scene = state.world.scenes.iter_mut().find(|scene| scene.id == scene_id).unwrap();
    for y in 60..80 {
        for x in 60..80 {
            scene.tiles[y][x] = create_empty_tile(x as i32, y as i32, "water");
        }
    }
    player.replace_state(state).unwrap();
    let next = frame(&mut player);
    assert!(difference(&first, &next) > 0.01, "the change is in the very next frame");
    assert_eq!(next.data(), frame(&mut player).data());
}
