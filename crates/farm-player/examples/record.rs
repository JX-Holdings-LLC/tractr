//! Records gameplay frames as PNGs for marketing footage.
//!
//!   cargo run --release -p farm-player --no-default-features --example record -- shot.json OUT_DIR
//!
//! shot.json: {"cart": "path.cart", "size": [1280, 720], "frames": 300, "every": 2, "skip_title": true,
//!             "scene": "scene-id", "at": [x, y], "time": 480,
//!             "clicks": [{"x": 10, "y": 20, "at": 5}],
//!             "keys": [{"key": "d", "from": 10, "to": 60}], "taps": [{"key": "t", "at": 70}]}
//! Frames before `start` are stepped but not written.
use farm_player::{InputEvent, MemorySaveStore, MemorySettingsStore, Player, PlayerOptions};
use serde::Deserialize;
use std::{env, fs, path::PathBuf};

#[derive(Deserialize)]
struct Hold {
    key: String,
    from: u32,
    to: u32,
}
#[derive(Deserialize)]
struct Tap {
    key: String,
    at: u32,
}
#[derive(Deserialize)]
struct Click {
    x: f32,
    y: f32,
    at: u32,
}
#[derive(Deserialize)]
struct Shot {
    cart: PathBuf,
    size: [u32; 2],
    frames: u32,
    #[serde(default = "one")]
    every: u32,
    #[serde(default)]
    start: u32,
    #[serde(default)]
    skip_title: bool,
    scene: Option<String>,
    at: Option<[i32; 2]>,
    facing: Option<String>,
    time: Option<u32>,
    dialogue: Option<[String; 2]>,
    shop: Option<String>,
    money: Option<i64>,
    #[serde(default)]
    keys: Vec<Hold>,
    #[serde(default)]
    taps: Vec<Tap>,
    #[serde(default)]
    clicks: Vec<Click>,
}
fn one() -> u32 {
    1
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let shot: Shot = serde_json::from_str(&fs::read_to_string(&args[1]).unwrap()).unwrap();
    let out = PathBuf::from(&args[2]);
    fs::create_dir_all(&out).unwrap();
    let options = PlayerOptions {
        seed: Some("marketing".into()),
        saves: Box::new(MemorySaveStore::default()),
        settings: Box::new(MemorySettingsStore::default()),
        ..PlayerOptions::standalone()
    };
    let mut player = Player::from_cartridge_bytes(&fs::read(&shot.cart).unwrap(), options).unwrap();
    let [w, h] = shot.size;
    let dt = 1.0 / 60.0;
    if shot.skip_title {
        player.step(dt, &[], w, h).unwrap();
        player.step(dt, &[InputEvent::KeyDown { key: "enter".into(), repeat: false }], w, h).unwrap();
        player.step(dt, &[InputEvent::KeyUp { key: "enter".into() }], w, h).unwrap();
        for _ in 0..30 {
            player.step(dt, &[], w, h).unwrap();
        }
        let mut state = player.state().expect("in game").clone();
        if let Some(scene) = &shot.scene {
            state.player.scene_id = scene.clone();
        }
        if let Some([x, y]) = shot.at {
            state.player.x = farm_sim::units::tile_center(x);
            state.player.y = farm_sim::units::tile_center(y);
        }
        if let Some(f) = &shot.facing {
            state.player.direction = f.clone();
        }
        if let Some(t) = shot.time {
            state.clock.time_minutes = t;
        }
        if let Some([npc, dialogue]) = &shot.dialogue {
            state.dialogue = Some(farm_sim::schema::DialogueState {
                npc_id: npc.clone(),
                dialogue_id: dialogue.clone(),
                line: None,
            });
        }
        if let Some(shop) = &shot.shop {
            state.shop = Some(farm_sim::schema::ShopSession { shop_id: shop.clone() });
        }
        if let Some(m) = shot.money {
            state.player.money = m;
        }
        player.replace_state(state).unwrap();
    }
    let mut written = 0;
    for frame in 0..shot.frames {
        let mut events = Vec::new();
        for k in &shot.keys {
            if k.from == frame {
                events.push(InputEvent::KeyDown { key: k.key.clone(), repeat: false });
            }
            if k.to == frame {
                events.push(InputEvent::KeyUp { key: k.key.clone() });
            }
        }
        for t in &shot.taps {
            if t.at == frame {
                events.push(InputEvent::KeyDown { key: t.key.clone(), repeat: false });
            }
            if t.at + 1 == frame {
                events.push(InputEvent::KeyUp { key: t.key.clone() });
            }
        }
        for c in &shot.clicks {
            if c.at == frame {
                events.push(InputEvent::PointerMove { x: c.x, y: c.y });
                events.push(InputEvent::PointerDown { x: c.x, y: c.y, button: farm_player::PointerButton::Primary });
            }
            if c.at + 1 == frame {
                events.push(InputEvent::PointerUp { x: c.x, y: c.y, button: farm_player::PointerButton::Primary });
            }
        }
        if frame >= shot.start && (frame - shot.start).is_multiple_of(shot.every) {
            let output = player.frame(dt, &events, w, h).unwrap();
            fs::write(out.join(format!("f{written:05}.png")), farm_render::encode_png(output.pixels)).unwrap();
            written += 1;
        } else {
            player.step(dt, &events, w, h).unwrap();
        }
    }
    println!("{written} frames");
}
