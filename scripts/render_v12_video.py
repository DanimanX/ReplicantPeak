#!/usr/bin/env python3
"""
ReplicantPeak v1.2.0 — Cyberpunk Promo Video Renderer (1920x1080 @ 30fps).

Full-bleed realistic moving cyberpunk environments + centered live-animated synth:
  - Background: 4 photorealistic empty Nano Banana 16:9 cyberpunk worlds with
    deep forward dolly-zoom & subtle gimbal sway, 3-layer parallax falling rain
    streaks, dual-layer drifting volumetric neon fog, floating embers,
    kick-reactive luminance breathing, and beat-synced RGB-glitch crossfades.
  - Center hero: Large, crisp, LIVE-ANIMATED ReplicantPeak v1.2 front panel
    driven by exact 30fps Rust DSP telemetry (real-time OLED oscilloscope, live
    amber parameter readout, 8 glowing voice LEDs, smoothly rotating v1.2 knobs,
    active mode pills, and pulsing section focus brackets).
  - Bottom bar: Sleek centered chapter strip + 48-band logarithmic spectrum.

Supports `--preview` to export 6 key frames as PNGs for visual inspection before
rendering the full 1080p MP4.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import sys
import time
import wave
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont


# Official Replicant Cyberpunk Palette
CYAN = (0, 245, 255)
MAGENTA = (255, 16, 128)
PURPLE = (168, 70, 255)
AMBER = (255, 174, 36)
LIME = (50, 255, 110)
DARK_BG = (5, 2, 11)
PANEL_BG = (10, 6, 20)

# Native assets/panel.png dimensions
PW_NAT, PH_NAT = 1180, 820


def load_font(paths, size):
    for p in paths:
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                pass
    return ImageFont.load_default()


def dolly_camera(img: Image.Image, tw: int, th: int, u: float, t_sec: float, mode: str) -> Image.Image:
    """Smooth continuous forward dolly-zoom + subtle organic gimbal sway into the vanishing point."""
    # Gentle continuous glide (never stops completely dead at ends)
    e = 0.25 * u + 0.75 * (u * u * (3.0 - 2.0 * u))
    sway_x = math.sin(t_sec * 0.62) * 0.008 + math.sin(t_sec * 1.15) * 0.003
    sway_y = math.cos(t_sec * 0.48) * 0.006
    iw, ih = img.size
    if mode == "dolly_in":
        scale = 1.00 + 0.19 * e
        cx, cy = 0.50 + sway_x, 0.505 - 0.015 * e + sway_y
    elif mode == "dolly_out":
        scale = 1.18 - 0.17 * e
        cx, cy = 0.50 + sway_x, 0.49 + 0.018 * e + sway_y
    elif mode == "glide_in":
        scale = 1.02 + 0.17 * e
        cx, cy = 0.485 + 0.03 * e + sway_x, 0.50 + sway_y
    else:
        scale = 1.00 + 0.18 * e
        cx, cy = 0.515 - 0.03 * e + sway_x, 0.505 - 0.01 * e + sway_y

    cw = iw / scale
    ch = ih / scale
    if cw / ch > tw / th:
        cw = ch * (tw / th)
    else:
        ch = cw * (th / tw)
    x0 = max(0.0, min(iw - cw, cx * iw - cw * 0.5))
    y0 = max(0.0, min(ih - ch, cy * ih - ch * 0.5))
    return img.crop((x0, y0, x0 + cw, y0 + ch)).resize((tw, th), Image.Resampling.BILINEAR)


def build_center_vignette(w: int, h: int) -> np.ndarray:
    """Balanced cinematic vignette: keeps outer neon architecture rich & vibrant, darkens edges slightly."""
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    nx = (xx / w - 0.5) * 2.0
    ny = (yy / h - 0.5) * 2.0
    r2 = nx * nx * 0.55 + ny * ny * 0.85
    vig = np.clip(1.0 - 0.34 * np.power(np.clip(r2, 0.0, 2.0), 1.4), 0.52, 1.0)
    top_gain = np.clip((yy / h) / 0.10, 0.56, 1.0)
    bot_gain = np.clip((1.0 - yy / h) / 0.12, 0.54, 1.0)
    return (vig * top_gain * bot_gain)[:, :, None].astype(np.float32)


def build_fog_field(w: int, h: int, seed: int = 42) -> np.ndarray:
    """Precompute a seamless low-frequency smooth volumetric fog texture (0..1) at quarter-res."""
    rng = np.random.default_rng(seed)
    gw, gh = 24, 14
    grid = rng.random((gh, gw), dtype=np.float32)
    # Upscale with bicubic for silky soft volumetric wisps
    im = Image.fromarray((grid * 255.0).astype(np.uint8)).resize((w // 4, h // 4), Image.Resampling.BICUBIC)
    im = im.filter(ImageFilter.GaussianBlur(radius=14))
    arr = np.asarray(im, dtype=np.float32) / 255.0
    # Contrast curve so fog has natural dark gaps and glowing wisps
    arr = np.clip((arr - 0.38) * 1.9, 0.0, 1.0)
    return arr


def init_atmosphere(w: int, h: int, seed: int = 2077) -> dict:
    """Pre-generate 3-layer parallax falling rain streaks and floating neon embers."""
    rng = np.random.default_rng(seed)
    rain_layers = []
    # (count, speed_y, speed_x, length, width, alpha_max)
    specs = [
        (160, 420.0, -75.0, 20.0, 1, 72),   # far fine rain
        (110, 740.0, -135.0, 34.0, 1, 118), # mid crisp rain
        (55, 1150.0, -210.0, 52.0, 2, 145), # near fast streaks
    ]
    for count, vy, vx, length, width, amax in specs:
        rain_layers.append({
            "x": rng.uniform(0, w, count),
            "y": rng.uniform(0, h, count),
            "vy": vy * rng.uniform(0.85, 1.18, count),
            "vx": vx * rng.uniform(0.88, 1.12, count),
            "len": length * rng.uniform(0.75, 1.30, count),
            "w": width,
            "a": rng.integers(int(amax * 0.45), amax + 1, count),
            "tint": rng.random(count),
        })
    # Subtle drifting bokeh embers / mist motes
    n_emb = 65
    embers = {
        "x": rng.uniform(0, w, n_emb),
        "y": rng.uniform(0, h, n_emb),
        "vx": rng.uniform(-22.0, 28.0, n_emb),
        "vy": rng.uniform(-38.0, -10.0, n_emb),
        "r": rng.uniform(1.5, 4.2, n_emb),
        "phase": rng.uniform(0, math.tau, n_emb),
        "tint": rng.random(n_emb),
    }
    fog_a = build_fog_field(w, h, seed=101)
    fog_b = build_fog_field(w, h, seed=202)
    return {"rain": rain_layers, "embers": embers, "fog_a": fog_a, "fog_b": fog_b}


def apply_atmosphere(
    bg_arr: np.ndarray,
    atmo: dict,
    t_sec: float,
    accent: tuple[int, int, int],
    kick: float,
    scene_idx: int,
) -> Image.Image:
    """Add drifting volumetric fog wisps, parallax rain streaks, and glowing embers."""
    h, w, _ = bg_arr.shape
    # 1) Dual-layer scrolling volumetric neon fog (fast quarter-res roll + resize)
    fa = np.roll(atmo["fog_a"], int(t_sec * 18) % atmo["fog_a"].shape[1], axis=1)
    fb = np.roll(atmo["fog_b"], -int(t_sec * 11) % atmo["fog_b"].shape[1], axis=1)
    fog_q = np.clip(fa * 0.60 + fb * 0.40, 0.0, 1.0)
    fog_full = np.asarray(
        Image.fromarray((fog_q * 255.0).astype(np.uint8)).resize((w, h), Image.Resampling.BILINEAR),
        dtype=np.float32,
    ) / 255.0
    # Stronger fog near bottom half for grounded cyberpunk mist
    yy = np.linspace(0.25, 1.0, h, dtype=np.float32)[:, None]
    fog_strength = (0.17 + kick * 0.09) * yy
    tint = np.array([
        accent[0] * 0.55 + 90.0 * 0.45,
        accent[1] * 0.55 + 110.0 * 0.45,
        accent[2] * 0.55 + 140.0 * 0.45,
    ], dtype=np.float32)
    out = bg_arr + (fog_full * fog_strength)[:, :, None] * tint[None, None, :]

    frame = Image.fromarray(np.clip(out, 0, 255).astype(np.uint8)).convert("RGBA")
    ov = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)

    # 2) 3-layer parallax rain (heaviest in skyline/tunnel, lighter mist in indoor hall)
    rain_mult = 1.0 if scene_idx in (0, 1) else (0.55 if scene_idx == 2 else 0.35)
    for layer in atmo["rain"]:
        xs = (layer["x"] + layer["vx"] * t_sec) % w
        ys = (layer["y"] + layer["vy"] * t_sec) % h
        lens = layer["len"]
        lw = layer["w"]
        alphas = layer["a"]
        tints = layer["tint"]
        count = len(xs)
        for i in range(count):
            a = int(alphas[i] * rain_mult * (0.9 + kick * 0.25))
            if a < 10:
                continue
            x0, y0 = float(xs[i]), float(ys[i])
            L = float(lens[i])
            dx = -L * 0.18
            dy = L
            if tints[i] < 0.35:
                col = (accent[0], accent[1], accent[2], a)
            elif tints[i] < 0.50:
                col = (MAGENTA[0], MAGENTA[1], MAGENTA[2], a)
            else:
                col = (210, 235, 250, a)
            d.line([(x0, y0), (x0 + dx, y0 + dy)], fill=col, width=lw)

    # 3) Floating glowing neon dust / ember motes
    emb = atmo["embers"]
    exs = (emb["x"] + emb["vx"] * t_sec + np.sin(t_sec * 1.1 + emb["phase"]) * 24.0) % w
    eys = (emb["y"] + emb["vy"] * t_sec) % h
    for i in range(len(exs)):
        twinkle = 0.45 + 0.55 * math.sin(t_sec * 3.2 + float(emb["phase"][i]))
        a = int((75 + kick * 65) * twinkle)
        if a < 16:
            continue
        r = float(emb["r"][i])
        cx, cy = float(exs[i]), float(eys[i])
        c = accent if emb["tint"][i] < 0.6 else (AMBER if emb["tint"][i] < 0.85 else MAGENTA)
        d.ellipse([cx - r * 2, cy - r * 2, cx + r * 2, cy + r * 2], fill=(c[0], c[1], c[2], a // 3))
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(min(255, c[0] + 60), min(255, c[1] + 60), min(255, c[2] + 60), a))

    return Image.alpha_composite(frame, ov)


def draw_knob_overlay(
    draw: ImageDraw.ImageDraw,
    cx: int,
    cy: int,
    r: int,
    val: float,
    color: tuple[int, int, int],
    highlight: bool = False,
):
    """Draw a live rotating synth knob arc + bright pointer over the real panel knob."""
    v = max(0.0, min(1.0, float(val)))
    # Cover static dark cap cleanly (keeping crisp outer tick ring)
    cap_r = max(4, r - 3)
    draw.ellipse(
        [cx - cap_r, cy - cap_r, cx + cap_r, cy + cap_r],
        fill=(14, 15, 24, 245),
        outline=(44, 52, 72, 220),
        width=1,
    )
    # Subtle outer track arc (135 deg to 405 deg in PIL clockwise-from-3-o'clock coords)
    start_deg = 135.0
    sweep_deg = 270.0
    end_deg = start_deg + sweep_deg * v
    bbox = [cx - r, cy - r, cx + r, cy + r]
    draw.arc(bbox, start=start_deg, end=start_deg + sweep_deg, fill=(38, 46, 62, 190), width=2)

    if highlight:
        # Pulsing outer halo when this knob is currently being tweaked
        hb = [cx - r - 4, cy - r - 4, cx + r + 4, cy + r + 4]
        draw.arc(hb, start=0, end=360, fill=(color[0], color[1], color[2], 125), width=2)

    if v > 0.01:
        draw.arc(bbox, start=start_deg, end=end_deg, fill=(color[0], color[1], color[2], 250), width=3)

    # Pointer needle
    ang = math.radians(end_deg)
    x0 = cx + math.cos(ang) * (r * 0.25)
    y0 = cy + math.sin(ang) * (r * 0.25)
    x1 = cx + math.cos(ang) * (r * 0.88)
    y1 = cy + math.sin(ang) * (r * 0.88)
    draw.line([(x0, y0), (x1, y1)], fill=(255, 255, 255, 255), width=2)
    draw.ellipse([cx - 2, cy - 2, cx + 2, cy + 2], fill=(color[0], color[1], color[2], 220))


def draw_focus_brackets(draw: ImageDraw.ImageDraw, box, color, alpha: int, arm: int = 18):
    x0, y0, x1, y1 = box
    c = (color[0], color[1], color[2], alpha)
    w = 3
    # Subtle inner tint
    draw.rectangle([x0, y0, x1, y1], outline=(color[0], color[1], color[2], max(20, alpha // 4)), width=1)
    # 4 bright corner L-brackets
    draw.line([(x0, y0 + arm), (x0, y0), (x0 + arm, y0)], fill=c, width=w)
    draw.line([(x1 - arm, y0), (x1, y0), (x1, y0 + arm)], fill=c, width=w)
    draw.line([(x0, y1 - arm), (x0, y1), (x0 + arm, y1)], fill=c, width=w)
    draw.line([(x1 - arm, y1), (x1, y1), (x1, y1 - arm)], fill=c, width=w)


def make_panel_halo(pw: int, ph: int, pad: int, color: tuple[int, int, int]) -> Image.Image:
    """Pre-render a soft glowing neon/white aura behind the floating synth panel."""
    img = Image.new("RGBA", (pw + pad * 2, ph + pad * 2), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Soft outer shadow/glow
    d.rounded_rectangle(
        [pad - 6, pad - 6, pad + pw + 6, pad + ph + 6],
        radius=14,
        fill=(color[0], color[1], color[2], 145),
    )
    img = img.filter(ImageFilter.GaussianBlur(radius=28))
    # Crisp dark contact drop shadow
    sd = Image.new("RGBA", (pw + pad * 2, ph + pad * 2), (0, 0, 0, 0))
    dd = ImageDraw.Draw(sd)
    dd.rounded_rectangle([pad - 2, pad + 4, pad + pw + 6, pad + ph + 14], radius=10, fill=(0, 0, 0, 215))
    sd = sd.filter(ImageFilter.GaussianBlur(radius=14))
    return Image.alpha_composite(img, sd)


def render_animated_panel(
    base_panel: Image.Image,
    tel: dict,
    mono: np.ndarray,
    fonts: dict,
    accent: tuple[int, int, int],
    t_sec: float,
) -> Image.Image:
    """Overlay live telemetry-driven OLED scope, knobs, LEDs & highlights on native 1180x820 panel."""
    ov = Image.new("RGBA", (PW_NAT, PH_NAT), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)

    kick = float(tel["kick"])
    voices = int(tel["voices"])
    focus = tel["focus"]
    knob_lbl = tel["knob"]
    knob_val = tel["kval"]
    patch_name = tel["patch"]
    sec_idx = int(tel["sec"])

    # 1) Top-right patch name & 8-segment voice bar
    d.rectangle([908, 22, 1166, 36], fill=(10, 12, 20, 255))
    for v in range(8):
        bx0 = 910 + v * 31
        lit = v < voices
        col = (0, 245, 255, 240) if lit else (28, 36, 50, 210)
        d.rectangle([bx0, 25, bx0 + 26, 33], fill=col)
    d.rectangle([908, 40, 988, 56], fill=(10, 12, 20, 255))
    d.text((910, 42), f"VOICES {voices}/8", fill=(170, 205, 220, 235), font=fonts["p_xs"])
    d.rectangle([1058, 44, 1168, 60], fill=(10, 12, 20, 255))
    d.text((1164, 46), patch_name, fill=(accent[0], accent[1], accent[2], 240), font=fonts["p_xs"], anchor="ra")

    # 2) OLED Display live screen (x=754..1150, y=90..294)
    # Clear patch title
    d.rectangle([800, 92, 995, 112], fill=(4, 14, 18, 255))
    d.text((804, 95), patch_name, fill=(AMBER[0], AMBER[1], AMBER[2], 255), font=fonts["p_oled_sm"])

    # Clear waveform window & draw live triggered oscilloscope
    ox0, oy0, ox1, oy1 = 760, 120, 1144, 196
    d.rectangle([ox0, oy0, ox1, oy1], fill=(3, 12, 16, 255))
    mid_y = (oy0 + oy1) // 2
    d.line([(ox0, mid_y), (ox1, mid_y)], fill=(12, 46, 56, 170), width=1)
    # Trigger on rising zero-crossing
    trig = 0
    for k in range(1, min(512, len(mono) - 1)):
        if mono[k - 1] <= 0.0 and mono[k] > 0.0:
            trig = k
            break
    pts = []
    ow = ox1 - ox0
    oh = oy1 - oy0
    for px in range(0, ow, 2):
        idx = trig + int(px * (560.0 / ow))
        val = float(mono[min(idx, len(mono) - 1)])
        py = int(mid_y - val * (oh * 0.44))
        py = max(oy0 + 3, min(oy1 - 3, py))
        pts.append((ox0 + px, py))
    if len(pts) > 1:
        d.line(pts, fill=(0, 230, 255, 150), width=4)
        d.line(pts, fill=(220, 255, 255, 255), width=2)

    # Subtle OLED horizontal scanlines
    for sy in range(oy0, oy1, 4):
        d.line([(ox0, sy), (ox1, sy)], fill=(0, 0, 0, 55), width=1)

    # 8 OLED Voice LEDs (y=210)
    for v in range(8):
        lx = int(792 + v * 45.6)
        ly = 210
        if v < voices:
            d.ellipse([lx - 9, ly - 9, lx + 9, ly + 9], fill=(0, 235, 255, 85))
            d.ellipse([lx - 5, ly - 5, lx + 5, ly + 5], fill=(0, 245, 255, 255))
            d.ellipse([lx - 2, ly - 2, lx + 2, ly + 2], fill=(255, 255, 255, 255))
        else:
            d.ellipse([lx - 4, ly - 4, lx + 4, ly + 4], fill=(16, 36, 44, 220))

    # Clear & draw live amber parameter readout (x=758..982, y=224..274)
    d.rectangle([758, 224, 982, 274], fill=(4, 14, 18, 255))
    d.text((762, 228), f"LIVE  ·  {knob_lbl}", fill=(0, 235, 255, 235), font=fonts["p_xs"])
    d.text((762, 244), knob_val, fill=(AMBER[0], AMBER[1], AMBER[2], 255), font=fonts["p_oled_lg"])

    # Bottom OLED patch bar text
    d.rectangle([814, 342, 956, 358], fill=(8, 16, 22, 255))
    d.text((818, 344), f"0{sec_idx + 1}/32   {patch_name}", fill=(195, 235, 245, 240), font=fonts["p_xs"])

    # 3) Live Animated Knobs (new v1.2 features!)
    pulse = 0.5 + 0.5 * math.sin(t_sec * 8.0)
    # OSC 1, 2, 3: Vsync, Density, FM (exact native 1180x820 centers)
    draw_knob_overlay(d, 134, 244, 31, tel["vsync"], CYAN, highlight=("VSYNC" in knob_lbl))
    draw_knob_overlay(d, 208, 244, 31, tel["density"], CYAN, highlight=("DENS" in knob_lbl or "ANIMATE" in knob_lbl))
    draw_knob_overlay(d, 217, 336, 19, tel["fm"], CYAN, highlight=("FM" in knob_lbl))
    draw_knob_overlay(d, 459, 336, 19, tel["fm"] * 0.88, MAGENTA, highlight=("FM" in knob_lbl))
    draw_knob_overlay(d, 701, 336, 19, tel["fm"] * 0.72, LIME, highlight=("FM" in knob_lbl))

    # Filter: Cutoff, Reso, Drive, Post-Filter Dist
    draw_knob_overlay(d, 59, 450, 32, tel["cutoff"], MAGENTA, highlight=("CUTOFF" in knob_lbl))
    draw_knob_overlay(d, 114, 444, 20, tel["reso"], MAGENTA)
    draw_knob_overlay(d, 162, 444, 20, tel["drive"], MAGENTA, highlight=("DIST" in knob_lbl and sec_idx == 0))
    draw_knob_overlay(d, 210, 444, 20, tel["post"], MAGENTA, highlight=("POST" in knob_lbl))

    # Update cutoff Hz readout under knob (matching OLED readout when cutoff active)
    cut_hz = 100.0 * ((12000.0 / 100.0) ** float(tel["cutoff"]))
    cut_txt = knob_val if knob_lbl == "FILTER CUTOFF" else (
        f"{cut_hz / 1000.0:.2f} kHz" if cut_hz >= 1000.0 else f"{cut_hz:.0f} Hz"
    )
    d.rectangle([20, 484, 98, 504], fill=(10, 11, 18, 255))
    d.text((59, 488), cut_txt, fill=(230, 240, 250, 240), font=fonts["p_xs"], anchor="ma")

    # Voice & Unison knobs (compact 13px radius)
    draw_knob_overlay(d, 954, 431, 12, tel["unison"], CYAN, highlight=("UNISON" in knob_lbl))
    draw_knob_overlay(d, 1012, 431, 12, 0.76 if sec_idx >= 2 else 0.42, CYAN, highlight=("SPRD" in knob_lbl))

    # Voice Mode pill highlight (MONO LG + ANM 1 in section 2+)
    if sec_idx >= 2:
        d.rounded_rectangle([1044, 500, 1086, 519], radius=2, fill=(0, 215, 255, 215), outline=CYAN)
        d.text((1065, 510), "MONO LG", fill=(5, 10, 16, 255), font=fonts["p_tiny"], anchor="mm")
        if pulse > 0.35 or kick > 0.3:
            d.rounded_rectangle([1088, 500, 1120, 519], radius=2, fill=(255, 16, 128, 220), outline=MAGENTA)
            d.text((1104, 510), "ANM 1", fill=(255, 255, 255, 255), font=fonts["p_tiny"], anchor="mm")

    # 8 Voice LEDs in VOICE & UNISON section
    for v in range(8):
        lx = int(953 + v * 26.7)
        ly = 564
        if v < voices:
            d.ellipse([lx - 6, ly - 6, lx + 6, ly + 6], fill=(0, 235, 255, 95))
            d.ellipse([lx - 3, ly - 3, lx + 3, ly + 3], fill=(200, 255, 255, 255))
    d.rectangle([938, 584, 1048, 598], fill=(10, 11, 18, 255))
    d.text((940, 586), f"{voices} VOICES ACTIVE", fill=(160, 200, 220, 230), font=fonts["p_tiny"])

    # FX knobs: Drive, Chorus, Delay, Reverb
    draw_knob_overlay(d, 564, 684, 36, tel["fx_dist"], (90, 165, 255), highlight=("GLOBAL DIST" in knob_lbl))
    draw_knob_overlay(d, 642, 684, 36, tel["chorus"], (90, 165, 255), highlight=(sec_idx == 3))
    draw_knob_overlay(d, 876, 684, 36, tel["delay"], (90, 165, 255), highlight=(sec_idx == 1 or sec_idx == 3))
    draw_knob_overlay(d, 1110, 684, 36, tel["reverb"], CYAN, highlight=("DATTORRO" in knob_lbl))

    # Update FX mode pills when active
    if sec_idx >= 2:
        d.rounded_rectangle([526, 760, 732, 778], radius=2, fill=(45, 95, 205, 235), outline=(120, 195, 255, 255))
        d.text((629, 769), "CH: ENSEMBLE", fill=(240, 250, 255, 255), font=fonts["p_xs"], anchor="mm")
    if sec_idx == 1:
        d.rounded_rectangle([736, 760, 944, 778], radius=2, fill=(45, 95, 205, 235), outline=(120, 195, 255, 255))
        d.text((840, 769), "DLY: 1/2 PING-PONG", fill=(240, 250, 255, 255), font=fonts["p_xs"], anchor="mm")
    if sec_idx >= 2:
        d.rounded_rectangle([948, 760, 1156, 778], radius=2, fill=(0, 155, 195, 235), outline=CYAN)
        d.text((1052, 769), "REV: LARGE HALL", fill=(240, 252, 255, 255), font=fonts["p_xs"], anchor="mm")

    # 4) Pulsing Section Focus Brackets around the currently showcased v1.2 feature
    focus_boxes = {
        "osc": (16, 68, 730, 378),
        "filter": (16, 390, 438, 608),
        "voice": (930, 390, 1164, 608),
        "fx": (518, 620, 1164, 786),
    }
    if focus in focus_boxes:
        alpha = int(155 + 95 * max(pulse * 0.5, kick))
        draw_focus_brackets(d, focus_boxes[focus], accent, alpha, arm=22)

    return Image.alpha_composite(base_panel, ov)


def apply_glitch_slice(arr: np.ndarray, strength: float, seed: int) -> np.ndarray:
    """Brief crisp horizontal cyberpunk RGB-split glitch during scene cuts."""
    if strength <= 0.02:
        return arr
    out = arr.copy()
    h, w, _ = out.shape
    rng = np.random.default_rng(seed)
    n_slices = int(4 + 10 * strength)
    for _ in range(n_slices):
        y0 = int(rng.integers(0, h - 20))
        sh = int(rng.integers(6, 36))
        shift = int(rng.integers(-45, 45) * strength)
        if shift == 0:
            continue
        # Shift red & blue channels slightly differently
        out[y0:y0 + sh, :, 0] = np.roll(out[y0:y0 + sh, :, 0], shift, axis=1)
        out[y0:y0 + sh, :, 2] = np.roll(out[y0:y0 + sh, :, 2], -shift // 2, axis=1)
    return out


def render_video(
    wav_path: str,
    tel_path: str,
    panel_path: str,
    scene_paths: list[str],
    out_mp4: str,
    preview_dir: str | None = None,
):
    print(f"Loading audio: {wav_path}")
    with wave.open(wav_path, "rb") as wv:
        rate = wv.getframerate()
        nframes = wv.getnframes()
        dur = nframes / float(rate)
        audio = np.frombuffer(wv.readframes(nframes), dtype=np.int16).astype(np.float32) / 32768.0
        audio = audio.reshape(-1, 2)
        audio_l, audio_r = audio[:, 0], audio[:, 1]

    with open(tel_path, "r") as f:
        telemetry = json.load(f)

    fps = 30
    total_frames = int(dur * fps)
    W, H = 1920, 1080
    print(f"Audio: {dur:.2f}s | Frames: {total_frames} @ {fps} fps | {W}x{H}")

    scenes = []
    for sp in scene_paths:
        print(f"Loading scene: {sp}")
        scenes.append(Image.open(sp).convert("RGB"))

    base_panel = Image.open(panel_path).convert("RGBA")
    if base_panel.size != (PW_NAT, PH_NAT):
        base_panel = base_panel.resize((PW_NAT, PH_NAT), Image.Resampling.LANCZOS)

    # Panel placement: centered large hero floating inside the moving cyberpunk world
    pw, ph = 1140, int(PH_NAT * (1140 / PW_NAT))  # 1140 x 792
    px, py = (W - pw) // 2, 118
    halo_pad = 68

    # Pre-render colored neon halos for each section
    halos = [
        make_panel_halo(pw, ph, halo_pad, CYAN),
        make_panel_halo(pw, ph, halo_pad, MAGENTA),
        make_panel_halo(pw, ph, halo_pad, PURPLE),
        make_panel_halo(pw, ph, halo_pad, CYAN),
    ]

    # macOS + Linux fallback fonts
    bold_f = [
        "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf",
        "/System/Library/Fonts/Supplemental/DIN Condensed Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/usr/share/fonts/TTF/RobotoCondensed-Bold.ttf",
    ]
    mono_f = [
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "/Library/Fonts/SourceCodePro-Medium.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf",
    ]
    fonts = {
        "brand": load_font(bold_f, 44),
        "brand_sub": load_font(mono_f, 14),
        "badge_lg": load_font(bold_f, 24),
        "badge_sm": load_font(mono_f, 11),
        "sec_title": load_font(bold_f, 24),
        "sec_sub": load_font(bold_f, 15),
        "hero": load_font(bold_f, 64),
        "hero_sub": load_font(mono_f, 17),
        "p_oled_lg": load_font(mono_f, 22),
        "p_oled_sm": load_font(mono_f, 14),
        "p_xs": load_font(mono_f, 11),
        "p_tiny": load_font(mono_f, 9),
    }

    vignette = build_center_vignette(W, H)
    atmo = init_atmosphere(W, H, seed=2077)

    # 4 sections aligned with 116 BPM (bar = 2.06897s)
    bar_s = 60.0 / 116.0 * 4.0
    chapters = [
        (0.0, 6.0 * bar_s, 0, "dolly_in", CYAN,
         "01 // OTA 24dB + 3-STAGE DISTORTION",
         "2X HQ Oversampling  |  Pre-Filter Drive  |  Post-Filter Dist  |  TnT Sadtouch .syx"),
        (6.0 * bar_s, 12.0 * bar_s, 1, "glide_in", MAGENTA,
         "02 // NEW OXFORD NCO & 64 WAVETABLES",
         "Virtual Hard-Sync (Vsync)  |  Saw Density  |  FM 1>2>3>1  |  Ping-Pong Delay"),
        (12.0 * bar_s, 18.0 * bar_s, 2, "dolly_in", PURPLE,
         "03 // UNISON 4X, MONO LG & MOD MATRIX",
         "16-Slot Mod Matrix  |  Animate 1 & 2  |  Aftertouch  |  Ensemble Chorus"),
        (18.0 * bar_s, dur + 0.1, 3, "dolly_out", CYAN,
         "04 // MODULATED DATTORRO HALL FINALE",
         "Figure-8 Plate/Hall Reverb  |  Shimmer Wavetables  |  Zero-Alloc Rust DSP"),
    ]
    xfade_s = 0.85

    # 48-band logarithmic FFT spectrum
    fft_n = 2048
    freqs = np.fft.rfftfreq(fft_n, 1.0 / rate)
    num_bars = 48
    edges = np.geomspace(40.0, 15000.0, num_bars + 1)
    band_slices = []
    for b in range(num_bars):
        idx = np.where((freqs >= edges[b]) & (freqs < edges[b + 1]))[0]
        if len(idx) == 0:
            idx = np.array([int(np.argmin(np.abs(freqs - edges[b])))])
        band_slices.append(idx)
    hann = np.hanning(fft_n).astype(np.float32)
    prev_mags = np.zeros(num_bars, dtype=np.float32)

    preview_frames = None
    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        # Render frames just before & at key moments so FFT smoothing warms up
        targets = [int(t * fps) for t in (1.8, 9.5, 17.5, 29.5, 42.5, 46.2)]
        preview_frames = set(targets)
        frame_iter = []
        for tf in targets:
            for k in range(max(0, tf - 6), tf + 1):
                if k not in frame_iter:
                    frame_iter.append(k)
        proc = None
        print(f"PREVIEW MODE: rendering {len(targets)} keyframes to {preview_dir}")
    else:
        os.makedirs(os.path.dirname(os.path.abspath(out_mp4)), exist_ok=True)
        ffmpeg_cmd = [
            "ffmpeg", "-y",
            "-f", "rawvideo", "-vcodec", "rawvideo",
            "-s", f"{W}x{H}", "-pix_fmt", "rgb24", "-r", str(fps),
            "-i", "-",
            "-i", wav_path,
            "-c:v", "libx264", "-preset", "medium", "-crf", "19",
            "-pix_fmt", "yuv420p", "-movflags", "+faststart",
            "-c:a", "aac", "-b:a", "320k",
            "-shortest", out_mp4,
        ]
        print(f"Encoding to {out_mp4}...")
        proc = subprocess.Popen(ffmpeg_cmd, stdin=subprocess.PIPE)
        frame_iter = range(total_frames)

    t_start = time.time()
    for frame_idx in frame_iter:
        t_sec = frame_idx / float(fps)
        tel = telemetry[min(frame_idx, len(telemetry) - 1)]
        kick = float(tel["kick"])

        # Chapter lookup
        ch_idx = 0
        for i, (s0, s1, *_r) in enumerate(chapters):
            if t_sec >= s0:
                ch_idx = i
        s0, s1, sc_i, kb_mode, accent, ch_title, ch_desc = chapters[ch_idx]
        ch_u = max(0.0, min(1.0, (t_sec - s0) / max(0.01, s1 - s0)))

        # Background + continuous forward dolly-zoom + subtle gimbal sway
        bg_img = dolly_camera(scenes[sc_i], W, H, ch_u, t_sec, kb_mode)
        arr = np.asarray(bg_img, dtype=np.float32)

        # Beat-synced crossfade + brief RGB glitch at section cut
        glitch_str = 0.0
        if ch_idx > 0 and (t_sec - s0) < xfade_s:
            dt = t_sec - s0
            alpha = dt / xfade_s
            alpha = alpha * alpha * (3.0 - 2.0 * alpha)
            _, _, p_sc, p_kb, *_ = chapters[ch_idx - 1]
            p_arr = np.asarray(dolly_camera(scenes[p_sc], W, H, 1.0, t_sec, p_kb), dtype=np.float32)
            arr = p_arr * (1.0 - alpha) + arr * alpha
            if dt < 0.28:
                glitch_str = (1.0 - dt / 0.28) * 0.9

        # Subtle kick-reactive exposure lift + balanced cinematic vignette
        arr *= vignette * (0.98 + kick * 0.10)

        if glitch_str > 0.02:
            arr = apply_glitch_slice(arr, glitch_str, frame_idx)

        # Add volumetric drifting fog, 3-layer parallax rain streaks & glowing embers
        frame = apply_atmosphere(arr, atmo, t_sec, accent, kick, sc_i)

        # Intro fade-in & outro fade-out applied to background
        if t_sec < 0.9 or t_sec > dur - 1.4:
            fade = (t_sec / 0.9) ** 1.1 if t_sec < 0.9 else max(0.0, (dur - t_sec) / 1.4) ** 1.3
            fa = np.asarray(frame, dtype=np.float32)
            fa[:, :, :3] *= fade
            frame = Image.fromarray(np.clip(fa, 0, 255).astype(np.uint8))

        # Audio slice for scope & spectrum
        sp = int(t_sec * rate)
        if sp + fft_n < len(audio_l):
            mono = 0.5 * (audio_l[sp:sp + fft_n] + audio_r[sp:sp + fft_n])
        else:
            mono = np.zeros(fft_n, dtype=np.float32)

        # 1) Floating neon halo + LIVE animated ReplicantPeak panel (left hero)
        halo = halos[ch_idx]
        if kick > 0.05:
            # Slightly brighten halo on kick
            halo_copy = halo.copy()
            a_ch = halo_copy.split()[3].point(lambda p: min(255, int(p * (0.85 + kick * 0.35))))
            halo_copy.putalpha(a_ch)
            frame.alpha_composite(halo_copy, (px - halo_pad, py - halo_pad))
        else:
            frame.alpha_composite(halo, (px - halo_pad, py - halo_pad))

        anim_panel = render_animated_panel(base_panel, tel, mono, fonts, accent, t_sec)
        scaled_panel = anim_panel.resize((pw, ph), Image.Resampling.BILINEAR)
        frame.alpha_composite(scaled_panel, (px, py))

        # 2) Clean crisp HUD overlays (matching Another Machines iconic framing)
        ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        d = ImageDraw.Draw(ov)

        # Thin neon border around the live panel
        d.rounded_rectangle(
            [px - 1, py - 1, px + pw + 1, py + ph + 1],
            radius=6,
            outline=(accent[0], accent[1], accent[2], int(145 + 90 * kick)),
            width=2,
        )

        # --- Top-Left Brand Lockup ---
        d.text((48, 28), "REPLICANT", fill=(242, 250, 255, 250), font=fonts["brand"])
        d.text((286, 28), "PEAK", fill=(CYAN[0], CYAN[1], CYAN[2], 255), font=fonts["brand"])
        d.rounded_rectangle(
            [404, 36, 478, 68],
            radius=4,
            fill=(accent[0], accent[1], accent[2], 42),
            outline=(accent[0], accent[1], accent[2], 235),
            width=2,
        )
        d.text((441, 52), "v1.2", fill=(245, 252, 255, 255), font=fonts["badge_lg"], anchor="mm")
        d.text(
            (50, 82),
            "NEW OXFORD HYBRID SYNTH  |  RUST DSP",
            fill=(185, 215, 232, 230),
            font=fonts["sec_sub"],
        )

        # --- Top-Center Compact Status Pill ---
        d.rounded_rectangle(
            [W // 2 - 245, 36, W // 2 + 245, 76],
            radius=6,
            fill=(6, 10, 18, 195),
            outline=(accent[0], accent[1], accent[2], 150),
            width=1,
        )
        d.text(
            (W // 2, 56),
            "116 BPM CYBERPUNK  |  48 kHz  |  2X HQ OS",
            fill=(210, 238, 250, 240),
            font=fonts["sec_sub"],
            anchor="mm",
        )

        # --- Top-Right Creator Badge ---
        bx0, by0, bx1, by1 = W - 218, 26, W - 46, 98
        d.rounded_rectangle(
            [bx0, by0, bx1, by1],
            radius=6,
            fill=(8, 10, 18, 200),
            outline=(accent[0], accent[1], accent[2], 200),
            width=2,
        )
        d.text(((bx0 + bx1) // 2, by0 + 25), "DANIMANX", fill=(245, 252, 255, 255), font=fonts["badge_lg"], anchor="mm")
        d.line([(bx0 + 18, by0 + 44), (bx1 - 18, by0 + 44)], fill=(accent[0], accent[1], accent[2], 130), width=1)
        d.text(((bx0 + bx1) // 2, by0 + 57), "VST3 · CLAP · AU", fill=(190, 225, 240, 230), font=fonts["badge_sm"], anchor="mm")

        # --- Bottom Centered Chapter Strip + 48-Band Spectrum ---
        sy0 = py + ph + 24  # 934
        sy1 = H - 30        # 1050
        d.rounded_rectangle(
            [px, sy0, px + pw, sy1],
            radius=8,
            fill=(6, 9, 16, 205),
            outline=(accent[0], accent[1], accent[2], 135),
            width=1,
        )
        # Left accent bar + title
        d.rectangle([px + 18, sy0 + 22, px + 24, sy0 + 78], fill=(accent[0], accent[1], accent[2], 255))
        d.text((px + 38, sy0 + 20), ch_title, fill=(242, 252, 255, 250), font=fonts["sec_title"])
        d.text((px + 38, sy0 + 54), ch_desc, fill=(182, 212, 228, 230), font=fonts["sec_sub"])

        # Track progress bar inside bottom-left box
        prog_x0, prog_x1, prog_y = px + 38, px + 636, sy1 - 24
        d.rectangle([prog_x0, prog_y, prog_x1, prog_y + 4], fill=(28, 40, 56, 220))
        fill_w = int((prog_x1 - prog_x0) * (t_sec / max(0.01, dur)))
        d.rectangle([prog_x0, prog_y, prog_x0 + fill_w, prog_y + 4], fill=(accent[0], accent[1], accent[2], 250))

        # Right side of strip: 40-band spectrum analyzer
        sp_x0, sp_y0, sp_w, sp_h = px + 664, sy0 + 18, pw - 682, sy1 - sy0 - 36
        d.rounded_rectangle(
            [sp_x0, sp_y0, sp_x0 + sp_w, sp_y0 + sp_h],
            radius=4,
            fill=(4, 10, 16, 235),
            outline=(55, 95, 125, 130),
            width=1,
        )
        spec = np.abs(np.fft.rfft(mono * hann)) / (fft_n * 0.24)
        raw_mags = np.array([float(np.mean(spec[idx])) for idx in band_slices], dtype=np.float32)
        db = 20.0 * np.log10(np.maximum(raw_mags, 1e-5))
        norm_db = np.clip((db + 58.0) / 54.0, 0.0, 1.0)
        prev_mags = np.maximum(norm_db, prev_mags * 0.80)

        pitch = (sp_w - 12) / float(num_bars)
        bw = max(3, int(pitch * 0.70))
        for b in range(num_bars):
            bh = int(prev_mags[b] * (sp_h - 10))
            if bh <= 1:
                continue
            bx = int(sp_x0 + 6 + b * pitch)
            by = sp_y0 + sp_h - 5 - bh
            frac = b / float(num_bars - 1)
            rc = int(accent[0] * (1.0 - frac * 0.4) + MAGENTA[0] * frac * 0.4)
            gc = int(accent[1] * (1.0 - frac * 0.3) + MAGENTA[1] * frac * 0.3)
            bc = int(accent[2] * (1.0 - frac * 0.2) + CYAN[2] * frac * 0.2)
            d.rectangle([bx, by, bx + bw, sp_y0 + sp_h - 5], fill=(rc, gc, bc, 225))
            d.rectangle([bx, by, bx + bw, min(by + 2, sp_y0 + sp_h - 5)], fill=(255, 255, 255, 245))

        # --- Brief sleek outro end card centered over left synth area (44.8s..47.6s) ---
        if 44.8 <= t_sec <= 47.6:
            a = 1.0
            if t_sec < 45.5:
                a = (t_sec - 44.8) / 0.7
            elif t_sec > 46.9:
                a = (47.6 - t_sec) / 0.7
            a = max(0.0, min(1.0, a))
            cx, cy = px + pw // 2, py + ph // 2
            d.rounded_rectangle(
                [cx - 390, cy - 88, cx + 390, cy + 88],
                radius=12,
                fill=(4, 7, 14, int(218 * a)),
                outline=(CYAN[0], CYAN[1], CYAN[2], int(210 * a)),
                width=2,
            )
            d.text((cx, cy - 28), "REPLICANT PEAK v1.2", fill=(245, 252, 255, int(255 * a)), font=fonts["hero"], anchor="mm")
            d.text((cx, cy + 26), "github.com/DanimanX/ReplicantPeak", fill=(CYAN[0], CYAN[1], CYAN[2], int(250 * a)), font=fonts["sec_title"], anchor="mm")
            d.text((cx, cy + 60), "FREE & OPEN SOURCE (MIT)  |  MACOS / LINUX / WINDOWS", fill=(190, 220, 238, int(235 * a)), font=fonts["sec_sub"], anchor="mm")

        comp = Image.alpha_composite(frame, ov).convert("RGB")

        if preview_frames is not None:
            if frame_idx in preview_frames:
                out_png = os.path.join(preview_dir, f"preview_f{frame_idx:04d}_{t_sec:.1f}s.png")
                comp.save(out_png)
                print(f"Saved preview: {out_png}")
        else:
            proc.stdin.write(comp.tobytes())
            if frame_idx % 120 == 0 or frame_idx == total_frames - 1:
                pct = (frame_idx + 1) / total_frames * 100.0
                el = time.time() - t_start
                spd = (frame_idx + 1) / max(0.01, el)
                print(f"Progress: {pct:5.1f}% ({frame_idx+1}/{total_frames}) | {spd:.1f} fps | {el:.1f}s")

    if proc is not None:
        proc.stdin.close()
        rc = proc.wait()
        if rc != 0:
            raise RuntimeError(f"ffmpeg failed with code {rc}")
        mb = os.path.getsize(out_mp4) / (1024.0 * 1024.0)
        print(f"Done! {out_mp4} ({mb:.2f} MiB) in {time.time() - t_start:.1f}s")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--wav", default="target/promo/cyberpunk_v12.wav")
    ap.add_argument("--telemetry", default="target/promo/cyberpunk_v12_telemetry.json")
    ap.add_argument("--panel", default="assets/panel.png")
    ap.add_argument("--out", default="assets/replicant_peak_v12_demo.mp4")
    ap.add_argument("--preview", default=None, help="Directory to save preview keyframes instead of encoding MP4")
    ap.add_argument("--scenes", nargs=4, required=True, help="4 background scene images")
    args = ap.parse_args()
    render_video(args.wav, args.telemetry, args.panel, args.scenes, args.out, args.preview)


if __name__ == "__main__":
    main()
