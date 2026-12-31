//! A host's whole-scene view (`HostView::fit_view`, the editor's Play Mode): the scene is in the
//! frame whole, between the HUD's bars, whatever the frame's shape; without it the game keeps
//! its own zoom and following camera.

mod common;

use common::Stores;
use farm_player::{HostView, Player, PlayerMode};
use farm_render::tiny_skia::Pixmap;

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
