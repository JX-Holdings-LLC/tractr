"""Tractr promo video: real gameplay footage from the player, framed and titled with Vixl.

    cd docs/brand/vixl/kit && python build_video.py            # writes out/video/tractr-promo.mp4
    python build_video.py footage                              # only re-record the gameplay clips
    python build_video.py cards plates film                    # only the Vixl parts and the edit

Needs the vixl CLI (with ffmpeg on PATH), cargo, and network for the Google fonts. Optional editor screenshots:
set EDITOR_SHOTS to a folder of full-size PNGs written by the editor's screenshot tests
(FRM_SCREENSHOT_DIR, see docs/brand/APP-UI.md), plus content-npc.png: the Content tab with the Old Farmer
selected. Without it the small references in fixtures/editor are used.

How it is made:
1. footage: `crates/farm-player/examples/record.rs` plays the sample cartridges headlessly with scripted
   key presses and writes every frame; ffmpeg turns each shot into an MP4. Nothing is staged or painted over:
   this is what the player draws.
2. plates: a Vixl timeline per shot, transparent where the footage shows, with the catalog frame and an animated
   caption; exported as PNG frames and laid over the footage with ffmpeg.
3. cards: the opening, the editor stills, the export card and the end card, as Vixl timelines.
4. film: Vixl's film-export joins the shots with crossfades and a synthesized score.
"""
import glob, json, os, shutil, subprocess, sys
from vx import run, D
from art import tractor, wheat, rect, ell, text
from build_marketing import (PAPER, LIGHT, RED, GREEN, SPROUT, MUST, SUN, INK, SHADOW, MUTED, KRAFT, SOIL,
                             WHEAT, STALK, F, C, frame, scene, seal_badge)

ROOT = os.path.abspath(os.path.join(D, "..", "..", "..", ".."))
OUT = os.path.join(D, "out", "video")
W, H, FPS = 1920, 1080, 30
WX, WY, WW, WH = 192, 44, 1536, 864          # the window the footage shows through
CART = os.path.join(ROOT, "fixtures", "golden", "cartridges")
RECORDER = os.path.join(ROOT, "target", "release", "examples", "record")


# ---------------------------------------------------------------- 1. footage

def farming_inputs():
    """Plant and water five tiles walking left, then sleep four nights watering each morning, then harvest."""
    keys, taps, f = [], [], 5
    for _ in range(5):
        taps += [{"key": "e", "at": f}, {"key": "q", "at": f + 6}]
        keys.append({"key": "a", "from": f + 10, "to": f + 22}); f += 26
    planted = f
    for _ in range(4):
        taps.append({"key": "z", "at": f}); f += 150
        for _ in range(5):
            keys.append({"key": "d", "from": f, "to": f + 12}); f += 14
            taps.append({"key": "q", "at": f}); f += 6
        keys.append({"key": "a", "from": f, "to": f + 60}); f += 64
    taps.append({"key": "z", "at": f}); f += 150
    harvest = f
    keys.append({"key": "d", "from": f, "to": f + 3}); f += 8
    for _ in range(6):
        taps.append({"key": "e", "at": f}); f += 8
        keys.append({"key": "d", "from": f, "to": f + 12}); f += 16
    return keys, taps, planted, harvest, f + 60


def footage_specs():
    keys, taps, planted, harvest, end = farming_inputs()
    farm = os.path.join(CART, "starter-farm.cart")
    plant_keys, plant_taps, f = [], [], 20
    for _ in range(5):
        plant_taps += [{"key": "e", "at": f}, {"key": "q", "at": f + 25}]
        plant_keys.append({"key": "a", "from": f + 50, "to": f + 62}); f += 75
    return {
        # name: (recorder spec, [(first frame, last frame, step)] to keep from what it writes)
        "plant": ({"cart": farm, "frames": f + 20, "skip_title": True, "at": [11, 6], "facing": "left",
                   "keys": plant_keys, "taps": plant_taps}, (0, f + 20, 2)),
        "grow": ({"cart": farm, "frames": end, "skip_title": True, "at": [11, 6], "facing": "left",
                  "keys": keys, "taps": taps}, (planted, harvest, 9)),
        "harvest": ({"cart": farm, "frames": end, "skip_title": True, "at": [11, 6], "facing": "left",
                     "keys": keys, "taps": taps}, (harvest - 20, end - 20, 2)),
        "talk": ({"cart": farm, "frames": 330, "skip_title": True, "at": [4, 5], "facing": "left",
                  "dialogue": ["npc-farmer", "dialogue-farmer-greeting"], "taps": [{"key": "2", "at": 110}]}, (0, 330, 2)),
        "shop": ({"cart": farm, "frames": 220, "skip_title": True, "at": [13, 3], "facing": "up",
                  "shop": "shop-general", "money": 250,
                  "clicks": [{"x": 1230, "y": 320, "at": 30}, {"x": 1230, "y": 404, "at": 70},
                             {"x": 1302, "y": 320, "at": 110}, {"x": 1230, "y": 571, "at": 150}]}, (0, 220, 2)),
        "cozy": ({"cart": os.path.join(CART, "cozy-garden.cart"), "frames": 240, "skip_title": True,
                  "keys": [{"key": "d", "from": 10, "to": 80}, {"key": "s", "from": 90, "to": 150},
                           {"key": "a", "from": 160, "to": 230}]}, (0, 240, 2)),
        "quest": ({"cart": os.path.join(CART, "quest-rpg.cart"), "frames": 240, "skip_title": True,
                   "scene": "scene-square", "at": [8, 5],
                   "keys": [{"key": "s", "from": 10, "to": 70}, {"key": "d", "from": 80, "to": 150},
                            {"key": "w", "from": 160, "to": 230}]}, (0, 240, 2)),
    }


def footage():
    subprocess.run(["cargo", "build", "--release", "-p", "farm-player", "--no-default-features", "--example", "record"],
                   cwd=ROOT, check=True)
    raw = os.path.join(OUT, "raw"); os.makedirs(raw, exist_ok=True)
    recorded = {}
    for name, (spec, (first, last, step)) in footage_specs().items():
        spec = {**spec, "size": [WW, WH]}
        key = json.dumps(spec, sort_keys=True)
        frames = recorded.get(key)
        if frames is None:
            frames = os.path.join(raw, name + "-frames")
            shutil.rmtree(frames, ignore_errors=True)
            path = os.path.join(raw, name + ".json")
            json.dump(spec, open(path, "w"))
            subprocess.run([RECORDER, path, frames], check=True)
            recorded[key] = frames
        keep = sorted(glob.glob(os.path.join(frames, "f*.png")))[first:last:step]
        listing = os.path.join(raw, name + ".txt")
        with open(listing, "w") as fh:
            fh.writelines(f"file '{p}'\nduration {1 / FPS}\n" for p in keep)
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", listing,
                        "-r", str(FPS), "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p",
                        os.path.join(raw, name + ".mp4")], check=True)
        print(f"footage {name}: {len(keep)} frames")


# ---------------------------------------------------------------- Vixl documents

def document(name, ops, ms, background=PAPER):
    """A 1920x1080 timeline document: fonts installed, ops applied atomically, poster PNG exported."""
    f = os.path.join(OUT, name + ".vixl")
    for p in (f, f[:-5] + ".png"):
        if os.path.exists(p): os.remove(p)
    run("new", f"{W}x{H}", "--background", background, "-o", f)
    for fam, wt in F:
        run("-p", f, "font", "install", fam, "--weight", str(wt))
    ops = [{"type": "timeline-set", "duration": ms, "fps": FPS, "loop_mode": "off"}] + ops
    opf = os.path.join(OUT, name + ".ops.json")
    json.dump(ops, open(opf, "w"), indent=1)
    res = json.loads(run("-p", f, "apply", opf))
    if res.get("warnings"): print(name, "warnings:", json.dumps(res["warnings"])[:1200])
    run("-p", f, "export", f[:-5] + ".png", "--time", str(ms - 1), "--overwrite")
    return f


def boxed(name, s, x, y, w, h, size, color, font, align="center", **kw):
    """Text fitted in a transparent box: centred or right-aligned copy."""
    return [rect(name + "-box", x, y, w, h, "transparent"),
            {"type": "text", "name": name, "text": s, "size": size, "color": color, "font": font, "align": align,
             "within": name + "-box", **kw}]


def flat(ops):
    return [o for g in ops for o in (g if isinstance(g, list) else [g])]


def names(ops, prefix):
    return [o["name"] for o in ops if o.get("name", "").startswith(prefix)]


def caption(fig, headline, note, start=150):
    """The bottom band: a red FIG. tag, an Alfa Slab headline and a Courier note, with their entrances."""
    y = WY + WH + 30
    ops = [rect("tag", WX, y + 8, 128, 40, RED, r=6),
           {"type": "text", "name": "tag-t", "text": fig, "size": 22, "color": PAPER, "font": "oswald-700",
            "tracking": 5, "within": "tag"},
           text("headline", headline, WX + 152, y - 4, 52, INK, "alfa-slab-one-400", tracking=2),
           boxed("note", note, WX + WW - 700, y + 8, 700, 40, 22, MUTED, "courier-prime-400", align="right")]
    anim = [{"type": "group", "targets": ["tag", "tag-t"], "name": "tag-g"},
            {"type": "animate-preset", "target": "tag-g", "preset": "slide-in-left", "start": start, "duration": 450,
             "distance": 60},
            {"type": "text-animate", "target": "headline", "preset": "fade-up", "unit": "char", "start": start + 150,
             "duration": 380, "stagger": 22, "mode": "in"},
            {"type": "animate-preset", "target": "note", "preset": "fade-in", "start": start + 600, "duration": 500}]
    return ops, anim


def paper_around_window():
    """One sheet of paper with the window cut out (wound the other way), so the grain runs across it unbroken."""
    d = f"M0 0 H{W} V{H} H0 Z M{WX} {WY} V{WY + WH} H{WX + WW} V{WY} Z"
    return [{"type": "shape", "shape": "path", "name": "sheet", "x": 0, "y": 0, "path": d, "fill": PAPER},
            {"type": "look", "target": "sheet", "look": "paper"}]


def window_rule():
    return rect("window-rule", WX - 7, WY - 7, WW + 14, WH + 14, "transparent", stroke=RED, stroke_width=3)


def side_wheat():
    ops = []
    for i, (x, l) in enumerate([(70, 0.06), (104, -0.07), (1816, -0.06), (1850, 0.07)]):
        ops += wheat(f"wh{i}", x, 1046, 230, WHEAT, lean=l, grains=8, stem=STALK, sw=4)
    return ops


# ---------------------------------------------------------------- 2. plates over the footage

PLATES = {
    # shot: (fig, headline, note, film duration ms)
    "plant": ("FIG. 2", "PLANT YOUR FIELDS", "Play Mode: press F5, then till, sow and water", 4200),
    "grow": ("FIG. 3", "WATCH IT GROW", "Seasons, weather and crops that need care", 4400),
    "harvest": ("FIG. 4", "BRING IN THE HARVEST", "Quests complete as you play", 3000),
    "talk": ("FIG. 6", "MEET THE NEIGHBOURS", "Dialogue with choices, written in forms", 4000),
    "shop": ("FIG. 7", "OPEN THE STORE", "Shops, prices and stock limits", 3400),
    "cozy": ("FIG. 8", "A COZY GARDEN", "Sample game: Cozy Garden", 2800),
    "quest": ("FIG. 9", "OR A VILLAGE QUEST", "Sample game: Quest RPG", 2800),
}


def plates():
    for shot, (fig, headline, note, ms) in PLATES.items():
        cap, anim = caption(fig, headline, note)
        ops = flat(paper_around_window() + [window_rule()] + side_wheat() + frame(W, H) + cap) + anim
        f = document(f"plate-{shot}", ops, ms, background="transparent")
        frames = os.path.join(OUT, f"plate-{shot}-frames")
        shutil.rmtree(frames, ignore_errors=True)
        run("-p", f, "export-timeline", "--format", "frames", "--out", frames + ".zip", "--fps", str(FPS), "--overwrite")
        shutil.unpack_archive(frames + ".zip", frames)
        pngs = sorted(glob.glob(os.path.join(frames, "**", "*.png"), recursive=True))
        # footage under the plate: the clip starts in the window, the plate's paper covers the rest
        clip = os.path.join(OUT, "raw", shot + ".mp4")
        pattern = os.path.join(os.path.dirname(pngs[0]), "frame_%05d.png")
        if not os.path.exists(pattern % 0):
            for i, p in enumerate(pngs):
                os.rename(p, os.path.join(os.path.dirname(pngs[0]), f"frame_{i:05d}.png"))
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                        "-f", "lavfi", "-i", f"color=c={PAPER}:s={W}x{H}:r={FPS}",
                        "-i", clip, "-framerate", str(FPS), "-i", pattern,
                        "-filter_complex",
                        f"[0][1]overlay={WX}:{WY}:shortest=0:eof_action=repeat[b];[b][2]overlay=0:0:eof_action=repeat",
                        "-t", str(ms / 1000), "-r", str(FPS), "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p",
                        os.path.join(OUT, f"shot-{shot}.mp4")], check=True)
        print("plate", shot)


# ---------------------------------------------------------------- 3. cards

def intro(ms=4200):
    """Kicker, script line, the tractor driving in under the sunburst, the ribbon wordmark."""
    ground = 560
    sc, tw, th = scene(960, W, H, ground, 1.0, rays=30)
    tr = names(sc, "tr-")
    ops = [{"type": "solid", "name": "paper", "color": PAPER}, {"type": "look", "target": "paper", "look": "paper"}]
    ops += sc
    ops += [rect("panel", 0, 740, W, H - 740, PAPER), {"type": "look", "target": "panel", "look": "paper"},
            rect("seam", 0, 740, W, 3, KRAFT)]
    for i, (x, l) in enumerate([(380, 0.05), (412, -0.08), (1508, -0.05), (1540, 0.08)]):
        ops += wheat(f"wh{i}", x, 760, 300, WHEAT, lean=l, grains=9, stem=STALK, sw=5)
    ops += [{"type": "shape", "shape": "ribbon", "name": "ribbon", "x": 470, "y": 712, "width": 980, "height": 178, "fill": RED},
            {"type": "text", "name": "wordmark", "text": "TRACTR", "size": 140, "color": PAPER, "font": "alfa-slab-one-400",
             "tracking": 10, "within": "ribbon"},
            {"type": "layer-style", "target": "wordmark", "name": "drop-shadow",
             "settings": {"dx": 5, "dy": 5, "blur": 0, "opacity": 1, "color": SHADOW}},
            boxed("kicker", "EST. 2026  ·  SEED No. 01", 460, 50, 1000, 40, 26, RED, "oswald-700", tracking=9),
            boxed("script", "Grow your own worlds!", 260, 88, 1400, 130, 96, INK, "lobster-400"),
            boxed("sub", "THE FARM GAME ENGINE", 360, 904, 1200, 64, 46, INK, "oswald-700", tracking=14),
            boxed("desc", "Plant crops · Raise critters · Ship to every platform", 360, 978, 1200, 44, 26, INK,
                  "courier-prime-400")]
    ops += seal_badge(1560, 210, 220, size=32)
    ops += frame(W, H)
    ops = flat(ops)
    anim = [{"type": "group", "targets": tr, "name": "tractor"},
            {"type": "motion", "recipe": "spin", "target": "rays", "turns": 0, "amount": 9, "duration": ms},
            {"type": "animate", "target": "sun", "property": "scale", "from": 0.7, "to": 1, "start": 0, "duration": 900, "intent": "entrance"},
            {"type": "animate", "target": "tractor", "property": "translate-x", "from": -1500, "to": 0, "start": 150,
             "duration": 1700, "easing": "ease-out-cubic"},
            {"type": "motion", "recipe": "wiggle", "target": "tractor", "property": "translate-y", "amount": 3,
             "frequency": 7, "start": 150, "duration": 1700},
            {"type": "group", "targets": ["ribbon", "wordmark"], "name": "logo"},
            {"type": "animate-preset", "target": "logo", "preset": "pop-in", "start": 1500, "duration": 550},
            {"type": "animate-preset", "target": "kicker", "preset": "fade-in", "start": 300, "duration": 500},
            {"type": "text-animate", "target": "script", "preset": "fade-up", "unit": "char", "start": 500,
             "duration": 420, "stagger": 35, "mode": "in"},
            {"type": "animate-preset", "target": "sub", "preset": "slide-in-up", "start": 2100, "duration": 500, "distance": 30},
            {"type": "animate-preset", "target": "desc", "preset": "fade-in", "start": 2450, "duration": 500},
            {"type": "group", "targets": ["seal", "seal-in", "seal-t"], "name": "seal-g"},
            {"type": "animate-preset", "target": "seal-g", "preset": "pop-in", "start": 2800, "duration": 450}]
    return document("card-intro", ops + anim, ms)


def editor_card(name, image, fig, headline, note, ms, zoom=(1.0, 1.08), focus=(0.5, 0.5)):
    """An editor screenshot in the window, with a slow push in."""
    from PIL import Image
    iw, ih = Image.open(image).size
    s = max(WW / iw, WH / ih)
    w, h = iw * s, ih * s
    x, y = WX + (WW - w) * focus[0], WY + (WH - h) * focus[1]
    cap, anim = caption(fig, headline, note)
    ops = [{"type": "solid", "name": "paper", "color": PAPER},
           rect("window", WX, WY, WW, WH, INK),
           {"type": "add", "path": image, "name": "shot", "x": round(x), "y": round(y), "width": round(w), "height": round(h)},
           {"type": "clip", "target": "shot", "base": "window"}]
    ops += paper_around_window() + [window_rule()] + side_wheat() + frame(W, H) + cap
    ops = flat(ops)
    anim = [{"type": "pivot", "target": "shot", "value": [focus[0], focus[1]]},
            {"type": "animate", "target": "shot", "property": "scale", "from": zoom[0], "to": zoom[1], "start": 0,
             "duration": ms, "easing": "ease-in-out-sine"}] + anim
    return document(name, ops + anim, ms)


def ship_card(ms=3800):
    """Four seed packets, one per platform the game exports to."""
    ops = [{"type": "solid", "name": "paper", "color": PAPER}, {"type": "look", "target": "paper", "look": "paper"},
           {"type": "shape", "shape": "sunburst", "name": "rays", "x": 960 - 1100, "y": 540 - 1100, "width": 2200,
            "height": 2200, "fill": MUST, "count": 36, "opacity": 0.35},
           {"type": "look", "target": "rays", "look": "halftone"},
           boxed("kicker", "FIG. 10  ·  FILE → EXPORT GAME", 460, 70, 1000, 40, 26, RED, "oswald-700", tracking=9),
           boxed("script", "Ship it everywhere!", 260, 112, 1400, 130, 92, INK, "lobster-400")]
    items = [("01", "WINDOWS", "One installer"), ("02", "LINUX", "AppImage ready"),
             ("03", "STEAM DECK", "Gamepad and all"), ("04", "THE WEB", "A demo for itch.io")]
    pw, ph, gap = 360, 470, 40
    x0 = (W - (4 * pw + 3 * gap)) / 2
    anim = [{"type": "motion", "recipe": "spin", "target": "rays", "turns": 0, "amount": 8, "duration": ms}]
    for i, (n, title, line) in enumerate(items):
        x, y = x0 + i * (pw + gap), 330
        k = f"p{i}"
        part = [rect(f"{k}-card", x, y, pw, ph, LIGHT, r=14, stroke=KRAFT, stroke_width=2),
                rect(f"{k}-band", x + 18, y + 18, pw - 36, 56, RED, r=8),
                {"type": "text", "name": f"{k}-no", "text": f"SEED No. {n}", "size": 24, "color": PAPER,
                 "font": "oswald-700", "tracking": 6, "within": f"{k}-band"},
                ell(f"{k}-sun", x + pw / 2 - 80, y + 110, 160, 160, SUN),
                {"type": "shape", "shape": "half-circle", "name": f"{k}-hill", "x": x + 40, "y": y + 230,
                 "width": pw - 80, "height": 70, "fill": GREEN},
                rect(f"{k}-title-s", x + 18, y + 318, pw - 36, 70, "transparent"),
                {"type": "text", "name": f"{k}-title", "text": title, "size": 46 if len(title) < 9 else 38, "color": RED,
                 "font": "alfa-slab-one-400", "tracking": 3, "within": f"{k}-title-s"},
                rect(f"{k}-line-s", x + 18, y + 392, pw - 36, 40, "transparent"),
                {"type": "text", "name": f"{k}-line", "text": line, "size": 22, "color": INK, "font": "courier-prime-400",
                 "within": f"{k}-line-s"}]
        if i == 3:
            part += tractor(f"{k}-tr", x + pw / 2 - 105, y + 140, 0.35, C)
        else:
            for j, (dx, l) in enumerate([(-34, -0.08), (0, 0.04), (34, 0.1)]):
                part += wheat(f"{k}-w{j}", x + pw / 2 + dx, y + 296, 150, WHEAT, lean=l, grains=7, stem=STALK, sw=4)
        part = flat(part)
        ops += part
        anim += [{"type": "group", "targets": [o["name"] for o in part], "name": f"{k}-g"},
                 {"type": "animate-preset", "target": f"{k}-g", "preset": "slide-in-up", "start": 350 + i * 140,
                  "duration": 550, "distance": 80}]
    ops += frame(W, H)
    ops = flat(ops)
    anim += [{"type": "animate-preset", "target": "kicker", "preset": "fade-in", "start": 0, "duration": 400},
             {"type": "text-animate", "target": "script", "preset": "fade-up", "unit": "char", "start": 100,
              "duration": 380, "stagger": 30, "mode": "in"}]
    return document("card-ship", ops + anim, ms)


def end_card(ms=5200):
    """The hero layout at video size: words on the packet panel, the tractor parked under the sun."""
    ground = 600
    sc, tw, th = scene(1400, W, H, ground, 0.86, rays=30)
    ops = [{"type": "solid", "name": "paper", "color": PAPER}, {"type": "look", "target": "paper", "look": "paper"}]
    ops += sc
    ops += [rect("panel", 0, 0, 900, H, PAPER), {"type": "look", "target": "panel", "look": "paper"},
            rect("seam", 900, 0, 4, H, KRAFT)]
    for i, (x, l) in enumerate([(950, 0.05), (982, -0.08), (1810, -0.05), (1840, 0.08)]):
        ops += wheat(f"wh{i}", x, 1044, 320, WHEAT, lean=l, grains=9, stem=STALK, sw=5)
    ops += [text("kicker", "EST. 2026  ·  SEED No. 01", 100, 110, 28, RED, "oswald-700", tracking=9),
            {"type": "shape", "shape": "ribbon", "name": "ribbon", "x": 76, "y": 170, "width": 780, "height": 170, "fill": RED},
            {"type": "text", "name": "wordmark", "text": "TRACTR", "size": 120, "color": PAPER, "font": "alfa-slab-one-400",
             "tracking": 8, "within": "ribbon"},
            {"type": "layer-style", "target": "wordmark", "name": "drop-shadow",
             "settings": {"dx": 4, "dy": 4, "blur": 0, "opacity": 1, "color": SHADOW}},
            text("script", "Grow your own worlds!", 100, 370, 84, INK, "lobster-400"),
            text("sub", "THE FARM GAME ENGINE", 100, 500, 44, INK, "oswald-700", tracking=12),
            text("desc", "Free to use until a game you make\nearns US$1,000,000. Source is public.", 100, 590, 28, INK,
                 "courier-prime-400", line_height=1.5),
            text("small", "The editor runs on Windows, Mac and Linux", 100, 712, 26, MUTED, "courier-prime-400"),
            rect("url-band", 100, 860, 700, 70, RED, r=8),
            {"type": "text", "name": "url", "text": "github.com/JX-Holdings-LLC/tractr", "size": 30, "color": PAPER,
             "font": "courier-prime-400", "within": "url-band"}]
    ops += seal_badge(1660, 76, 190, size=28)
    ops += frame(W, H)
    ops = flat(ops)
    anim = [{"type": "motion", "recipe": "spin", "target": "rays", "turns": 0, "amount": 10, "duration": ms},
            {"type": "group", "targets": ["ribbon", "wordmark"], "name": "logo"},
            {"type": "animate-preset", "target": "logo", "preset": "pop-in", "start": 250, "duration": 500},
            {"type": "animate-preset", "target": "kicker", "preset": "fade-in", "start": 0, "duration": 400},
            {"type": "text-animate", "target": "script", "preset": "fade-up", "unit": "char", "start": 600,
             "duration": 400, "stagger": 30, "mode": "in"},
            {"type": "animate-preset", "target": "sub", "preset": "slide-in-up", "start": 1200, "duration": 450, "distance": 24},
            {"type": "animate-preset", "target": "desc", "preset": "fade-in", "start": 1500, "duration": 500},
            {"type": "animate-preset", "target": "small", "preset": "fade-in", "start": 1700, "duration": 500},
            {"type": "group", "targets": ["url-band", "url"], "name": "url-g"},
            {"type": "animate-preset", "target": "url-g", "preset": "slide-in-left", "start": 1900, "duration": 500, "distance": 60},
            {"type": "group", "targets": ["seal", "seal-in", "seal-t"], "name": "seal-g"},
            {"type": "animate-preset", "target": "seal-g", "preset": "pop-in", "start": 2300, "duration": 450}]
    return document("card-end", ops + anim, ms)


def editor_image(name, fallback=None):
    folder = os.environ.get("EDITOR_SHOTS")
    if folder and os.path.exists(os.path.join(folder, name)):
        return os.path.join(folder, name)
    return os.path.join(ROOT, "fixtures", "editor", fallback or name)


CARDS = {
    "intro": lambda: intro(),
    "edit": lambda: editor_card("card-edit", editor_image("edit-mode.png"), "FIG. 1", "PAINT THE MAP",
                                "Edit Mode: tiles, layers, objects and lights", 3800, focus=(0.35, 0.5)),
    "content": lambda: editor_card("card-content", editor_image("content-npc.png", "content-editor.png"), "FIG. 5", "WRITE THE PEOPLE",
                                   "Content forms: no code needed", 3400, focus=(0.5, 0.35)),
    "ship": lambda: ship_card(),
    "end": lambda: end_card(),
}


def cards():
    for name, build in CARDS.items():
        build()
        print("card", name)


# ---------------------------------------------------------------- 4. the edit

ORDER = [("card-intro.vixl", 4200), ("card-edit.vixl", 3800), ("shot-plant.mp4", None), ("shot-grow.mp4", None),
         ("shot-harvest.mp4", None), ("card-content.vixl", 3400), ("shot-talk.mp4", None), ("shot-shop.mp4", None),
         ("shot-cozy.mp4", None), ("shot-quest.mp4", None), ("card-ship.vixl", 3800), ("card-end.vixl", 5200)]
FADE = 400


def score(total):
    """A plain folk tune in G at 112 bpm: piano melody, bass on the beat, a soft hi-hat, a bell at the end."""
    beat = 60000 / 112
    G, C_, D_, E = 55, 48, 50, 52
    chords = [G, G, C_, G, E - 12 + 12, C_, D_, D_]           # one per bar
    melody = [67, 71, 74, 71, 72, 76, 74, 71, 69, 72, 71, 67, 69, 71, 72, 74,
              74, 76, 79, 76, 72, 76, 74, 71, 72, 71, 69, 67, 66, 67, 69, 71]
    notes, bars = [], int(total / (4 * beat)) + 1
    for b in range(bars):
        root = chords[b % len(chords)]
        t0 = b * 4 * beat
        for k in range(4):
            notes.append({"midi": root - 12 + (7 if k % 2 else 0), "start": t0 + k * beat, "duration": beat * 0.9,
                          "instrument": "bass", "velocity": 0.55})
            notes.append({"start": t0 + k * beat + beat / 2, "duration": 60, "instrument": "hihat", "velocity": 0.12})
        if b >= 1 and t0 < total - 4 * beat:
            for k in range(4):
                m = melody[((b - 1) * 4 + k) % len(melody)]
                notes.append({"midi": m, "start": t0 + k * beat, "duration": beat * 0.95, "instrument": "piano",
                              "velocity": 0.42})
    notes = [n for n in notes if n["start"] < total - 600]
    notes.append({"midi": 79, "start": total - 3200, "duration": 2400, "instrument": "bell", "velocity": 0.35})
    notes.append({"midi": 43, "start": total - 3200, "duration": 2600, "instrument": "piano", "velocity": 0.4})
    return {"synth": {"instrument": "piano"}, "notes": notes, "start": 0, "volume": 0.8, "fade_out": 1500}


def film(output="tractr-promo.mp4", draft=False):
    shots, total = [], 0
    for i, (src, ms) in enumerate(ORDER):
        if ms is None:
            ms = PLATES[src[5:-4]][3]
        shot = {"source": os.path.join(OUT, src), "duration": ms}
        if i:
            shot["transition"] = FADE
            total -= FADE
        total += ms
        shots.append(shot)
    spec = {"version": 1, "width": W, "height": H, "fps": FPS, "shots": shots,
            "audio": [{**score(total), "duration": total}]}
    if draft:
        spec["quality"] = "draft"
    req = os.path.join(OUT, "film.json")
    target = os.path.join(OUT, output)
    if os.path.exists(target): os.remove(target)
    json.dump({"output": target, "spec": spec}, open(req, "w"), indent=1)
    print(run("workflow", "film-export", "--request", req, "--workspace", "/")[-1500:])


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    steps = sys.argv[1:] or ["footage", "plates", "cards", "film"]
    if "footage" in steps: footage()
    if "plates" in steps: plates()
    if "cards" in steps: cards()
    for s in steps:
        if s in CARDS: CARDS[s]()
    if "film" in steps: film()
    if "draft" in steps: film("tractr-promo-draft.mp4", draft=True)
