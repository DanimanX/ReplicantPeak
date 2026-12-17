#!/usr/bin/env python3
"""
Photorealistic 1920x1080 30fps video renderer for ReplicantPeak v1.2.0.

Composites 5 Nano Banana photorealistic cinema scenes with smooth Ken Burns camera
motion, crossfades, subtle studio vignette, real-time OLED oscilloscope, logarithmic
spectrum analyzer, voice activity LEDs from Rust engine telemetry, and a frosted
glass picture-in-picture preview of the real ReplicantPeak v1.2 plugin panel.
"""

import json
import math
import os
import subprocess
import sys
import time
import wave
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont


def load_font(paths, size):
    for p in paths:
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                pass
    return ImageFont.load_default()


def ken_burns_crop(img: Image.Image, target_w: int, target_h: int, t: float, mode: str) -> Image.Image:
    """Smooth eased sub-pixel Ken Burns zoom & pan from a 16:9 cinema still."""
    # Smooth cubic ease in-out
    u = t * t * (3.0 - 2.0 * t)
    iw, ih = img.size

    if mode == "zoom_in":
        scale = 1.0 + 0.08 * u
        cx, cy = 0.50 + 0.015 * u, 0.50 - 0.01 * u
    elif mode == "pan_right":
        scale = 1.06
        cx, cy = 0.47 + 0.06 * u, 0.50
    elif mode == "zoom_out":
        scale = 1.09 - 0.08 * u
        cx, cy = 0.51 - 0.02 * u, 0.49 + 0.01 * u
    elif mode == "pan_left":
        scale = 1.06
        cx, cy = 0.53 - 0.06 * u, 0.50
    else:
        scale = 1.02 + 0.05 * u
        cx, cy = 0.50, 0.52 - 0.03 * u

    crop_w = iw / scale
    crop_h = ih / scale
    # Enforce 16:9 aspect
    if crop_w / crop_h > target_w / target_h:
        crop_w = crop_h * (target_w / target_h)
    else:
        crop_h = crop_w * (target_h / target_w)

    x0 = max(0.0, min(iw - crop_w, cx * iw - crop_w * 0.5))
    y0 = max(0.0, min(ih - crop_h, cy * ih - crop_h * 0.5))
    return img.crop((x0, y0, x0 + crop_w, y0 + crop_h)).resize(
        (target_w, target_h), Image.Resampling.BILINEAR
    )


def build_vignette(w: int, h: int) -> np.ndarray:
    """Soft cinematic dark vignette + subtle bottom gradient for HUD legibility."""
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    nx = (xx / w - 0.5) * 2.0
    ny = (yy / h - 0.5) * 2.0
    r2 = nx * nx * 0.72 + ny * ny * 0.95
    vig = np.clip(1.0 - 0.42 * np.power(np.clip(r2, 0.0, 2.0), 1.35), 0.35, 1.0)
    # Darken very top (0..90px) and bottom (h-195..h) gently for sleek cinema HUD
    top_fade = np.clip(yy / 110.0, 0.42, 1.0)
    bot_fade = np.clip((h - yy) / 215.0, 0.28, 1.0)
    return (vig * top_fade * bot_fade)[:, :, None].astype(np.float32)


def render_video(asset_dir: str, out_mp4: str, panel_path: str, scene_paths: list[str]):
    wav_path = os.path.join(asset_dir, "v12_showcase.wav")
    tel_path = os.path.join(asset_dir, "v12_telemetry.json")

    print(f"Loading audio from {wav_path}...")
    with wave.open(wav_path, "rb") as wv:
        rate = wv.getframerate()
        nframes = wv.getnframes()
        dur = nframes / float(rate)
        audio = np.frombuffer(wv.readframes(nframes), dtype=np.int16).astype(np.float32) / 32768.0
        audio = audio.reshape(-1, 2)
        audio_l = audio[:, 0]
        audio_r = audio[:, 1]

    with open(tel_path, "r") as f:
        telemetry = json.load(f)

    fps = 30
    total_frames = int(dur * fps)
    w, h = 1920, 1080
    print(f"Audio: {dur:.2f}s | Frames: {total_frames} @ {fps} fps | {w}x{h}")

    scenes = []
    for sp in scene_paths:
        print(f"Loading cinema still: {sp}")
        scenes.append(Image.open(sp).convert("RGB"))

    # Panel picture-in-picture overlay (subtle sleek monitor preview)
    panel_pip = None
    if os.path.exists(panel_path):
        raw_panel = Image.open(panel_path).convert("RGBA")
        pip_w = 500
        pip_h = int(raw_panel.height * (pip_w / raw_panel.width))
        panel_pip = raw_panel.resize((pip_w, pip_h), Image.Resampling.LANCZOS)

    bold_paths = [
        "/usr/share/fonts/TTF/RobotoCondensed-Bold.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    ]
    reg_paths = [
        "/usr/share/fonts/TTF/Roboto-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ]
    mono_paths = [
        "/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/Roboto-Regular.ttf",
    ]

    font_hero = load_font(bold_paths, 56)
    font_title = load_font(bold_paths, 26)
    font_sub = load_font(reg_paths, 15)
    font_sec = load_font(bold_paths, 19)
    font_mono = load_font(mono_paths, 14)
    font_small = load_font(mono_paths, 12)

    vignette = build_vignette(w, h)

    # 5 timeline chapters matching v12_showcase.rs musical sections
    chapters = [
        (0.0, 10.4, 0, "zoom_in",
         "01 // ANALOG HEART",
         "Genuine TnT Sadtouch (.syx + 6-Slot Mod Matrix)  ·  2x Oversampled OTA 24 dB Sub",
         (0, 235, 255)),
        (10.4, 20.4, 1, "pan_right",
         "02 // EXPRESSIVE CS-80 BRASS",
         "Unison + Stereo Spread  ·  Saw Density  ·  Aftertouch & ModWheel  ·  Ensemble Chorus",
         (255, 185, 65)),
        (20.4, 30.4, 2, "zoom_out",
         "03 // NEW OXFORD NCO & 60 WAVETABLES",
         "Virtual Hard-Sync (Vsync)  ·  FM Triangle (1>2>3>1)  ·  1/2 Ping-Pong Tape Delay",
         (255, 95, 175)),
        (30.4, 40.6, 3, "pan_left",
         "04 // 3-STAGE ANALOG OVERDRIVE CLIMAX",
         "Pre-Filter Drive + Post-Filter Dist + 2x Global Dist  ·  Shimmer & Choral Wavetables",
         (85, 255, 210)),
        (40.6, 50.0, 4, "finale",
         "05 // MODULATED DATTORRO HALL FINALE",
         "Figure-8 Plate/Hall Reverb  ·  Zero-Alloc Rust DSP  ·  VST3 / CLAP / Standalone",
         (155, 205, 255)),
    ]
    xfade_s = 1.15

    # Precompute logarithmic FFT band bin edges (48 crisp bands)
    fft_n = 2048
    freqs = np.fft.rfftfreq(fft_n, 1.0 / rate)
    num_bars = 48
    edges = np.geomspace(36.0, 15500.0, num_bars + 1)
    band_slices = []
    for b in range(num_bars):
        idx = np.where((freqs >= edges[b]) & (freqs < edges[b + 1]))[0]
        if len(idx) == 0:
            nearest = int(np.argmin(np.abs(freqs - edges[b])))
            idx = np.array([nearest])
        band_slices.append(idx)
    hann = np.hanning(fft_n).astype(np.float32)
    prev_mags = np.zeros(num_bars, dtype=np.float32)

    ffmpeg_cmd = [
        "ffmpeg", "-y",
        "-f", "rawvideo",
        "-vcodec", "rawvideo",
        "-s", f"{w}x{h}",
        "-pix_fmt", "rgb24",
        "-r", str(fps),
        "-i", "-",
        "-i", wav_path,
        "-c:v", "libx264",
        "-preset", "medium",
        "-crf", "21",
        "-pix_fmt", "yuv420p",
        "-movflags", "+faststart",
        "-c:a", "aac",
        "-b:a", "320k",
        "-shortest",
        out_mp4,
    ]

    print(f"Encoding to {out_mp4}...")
    proc = subprocess.Popen(ffmpeg_cmd, stdin=subprocess.PIPE)
    t_start = time.time()

    for frame_idx in range(total_frames):
        t_sec = frame_idx / float(fps)

        # Find current chapter
        ch_idx = 0
        for idx, (s0, s1, *_rest) in enumerate(chapters):
            if t_sec >= s0:
                ch_idx = idx
        s0, s1, sc_i, kb_mode, ch_title, ch_desc, accent = chapters[ch_idx]
        ch_u = max(0.0, min(1.0, (t_sec - s0) / max(0.01, s1 - s0)))

        base_img = ken_burns_crop(scenes[sc_i], w, h, ch_u, kb_mode)
        arr = np.asarray(base_img, dtype=np.float32)

        # Smooth cinema crossfade from previous scene
        if ch_idx > 0 and (t_sec - s0) < xfade_s:
            alpha = (t_sec - s0) / xfade_s
            alpha = alpha * alpha * (3.0 - 2.0 * alpha)
            _, _, prev_sc, prev_kb, *_ = chapters[ch_idx - 1]
            prev_img = ken_burns_crop(scenes[prev_sc], w, h, 1.0, prev_kb)
            prev_arr = np.asarray(prev_img, dtype=np.float32)
            arr = prev_arr * (1.0 - alpha) + arr * alpha

        # Audio slice for scope + spectrum + subtle ambient reactive luminance
        sample_pos = int(t_sec * rate)
        if sample_pos + fft_n < len(audio_l):
            sl = audio_l[sample_pos:sample_pos + fft_n]
            sr_s = audio_r[sample_pos:sample_pos + fft_n]
        else:
            sl = np.zeros(fft_n, dtype=np.float32)
            sr_s = np.zeros(fft_n, dtype=np.float32)
        mono = 0.5 * (sl + sr_s)
        rms = float(np.sqrt(np.mean(mono * mono)))

        # Apply subtle cinematic vignette + gentle audio-reactive breathing
        arr *= vignette * (0.98 + min(0.07, rms * 0.22))

        # Intro fade-in (0..1.4s) & outro fade-to-black (48.4..50.0s)
        if t_sec < 1.4:
            arr *= (t_sec / 1.4) ** 1.2
        elif t_sec > dur - 1.5:
            arr *= max(0.0, (dur - t_sec) / 1.5) ** 1.4

        frame_img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode="RGB").convert("RGBA")

        # Draw sleek translucent glass HUD overlay
        overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        draw = ImageDraw.Draw(overlay)

        # --- Top-Left Brand Badge ---
        draw.rounded_rectangle([36, 26, 560, 92], radius=8, fill=(8, 12, 20, 155), outline=(accent[0], accent[1], accent[2], 120), width=1)
        draw.text((54, 34), "REPLICANT PEAK", fill=(235, 248, 255, 245), font=font_title)
        draw.text((285, 39), "v1.2", fill=(accent[0], accent[1], accent[2], 255), font=font_sec)
        draw.text((54, 66), "NEW OXFORD HYBRID SYNTH  ·  RUST  ·  VST3 / CLAP / STANDALONE", fill=(165, 195, 212, 220), font=font_small)

        # --- Top-Right Telemetry & 8 Real Engine Voice LEDs ---
        draw.rounded_rectangle([w - 490, 26, w - 36, 92], radius=8, fill=(8, 12, 20, 155), outline=(80, 130, 160, 110), width=1)
        secs = int(t_sec)
        frem = int((t_sec - secs) * fps)
        tc = f"TC 00:{secs // 60:02d}:{secs % 60:02d}:{frem:02d}  |  48 kHz  |  2X HQ OS"
        draw.text((w - 472, 36), tc, fill=(195, 230, 245, 235), font=font_mono)

        active_v = telemetry[min(frame_idx, len(telemetry) - 1)]["voices"] if telemetry else 0
        draw.text((w - 472, 65), "VOICES", fill=(130, 165, 185, 210), font=font_small)
        for v in range(8):
            cx = w - 404 + v * 26
            cy = 72
            lit = (v < active_v) and (rms > 0.004)
            if lit:
                draw.ellipse([cx - 8, cy - 8, cx + 8, cy + 8], fill=(0, 210, 255, 70))
                draw.ellipse([cx - 5, cy - 5, cx + 5, cy + 5], fill=(0, 235, 255, 245))
                draw.ellipse([cx - 2, cy - 2, cx + 2, cy + 2], fill=(255, 255, 255, 255))
            else:
                draw.ellipse([cx - 4, cy - 4, cx + 4, cy + 4], fill=(25, 42, 54, 200))
        draw.text((w - 178, 65), "100% REAL DSP", fill=(255, 190, 75, 230), font=font_small)

        # --- Frosted Glass Picture-in-Picture of Real v1.2 Plugin UI (10.8s..45.5s) ---
        if panel_pip is not None and 10.8 <= t_sec <= 45.5:
            pip_alpha = 1.0
            if t_sec < 11.8:
                pip_alpha = (t_sec - 10.8) / 1.0
            elif t_sec > 44.3:
                pip_alpha = (45.5 - t_sec) / 1.2
            pip_alpha = max(0.0, min(1.0, pip_alpha)) * 0.90

            pw, ph = panel_pip.size
            px = w - pw - 40
            py = 116
            draw.rounded_rectangle(
                [px - 8, py - 24, px + pw + 8, py + ph + 8],
                radius=8,
                fill=(6, 10, 18, int(190 * pip_alpha)),
                outline=(accent[0], accent[1], accent[2], int(150 * pip_alpha)),
                width=1,
            )
            draw.text(
                (px + 2, py - 19),
                "LIVE PLUGIN UI  ·  REPLICANT PEAK v1.2",
                fill=(185, 225, 240, int(230 * pip_alpha)),
                font=font_small,
            )
            pip_copy = panel_pip.copy()
            if pip_alpha < 0.99:
                a_ch = pip_copy.split()[3].point(lambda p: int(p * pip_alpha))
                pip_copy.putalpha(a_ch)
            overlay.alpha_composite(pip_copy, (px, py))

        # --- Bottom Studio Bar: Chapter Caption + Live OLED Scope + Log Spectrum ---
        bar_top = h - 152
        draw.rounded_rectangle([36, bar_top, w - 36, h - 26], radius=10, fill=(6, 10, 18, 175), outline=(70, 115, 145, 105), width=1)

        # Left side: Section Title & Feature Description
        draw.rectangle([54, bar_top + 18, 58, bar_top + 66], fill=(accent[0], accent[1], accent[2], 255))
        draw.text((70, bar_top + 16), ch_title, fill=(accent[0], accent[1], accent[2], 255), font=font_sec)
        draw.text((70, bar_top + 45), ch_desc, fill=(215, 232, 242, 235), font=font_sub)
        draw.text((70, bar_top + 78), "Audio rendered directly from ReplicantPeak v1.2.0 Rust engine (no external effects)", fill=(130, 162, 180, 200), font=font_small)

        # Center-Right: Hardware-style OLED Oscilloscope (260x88)
        ox0, oy0, ow, oh = 1015, bar_top + 18, 270, 88
        draw.rounded_rectangle([ox0, oy0, ox0 + ow, oy0 + oh], radius=5, fill=(3, 12, 16, 235), outline=(0, 190, 220, 130), width=1)
        mid_y = oy0 + oh // 2
        draw.line([(ox0 + 4, mid_y), (ox0 + ow - 4, mid_y)], fill=(12, 48, 58, 180), width=1)
        # Triggered zero-crossing window for rock-steady scope trace
        scope_win = 512
        trig = 0
        for k in range(1, 512):
            if mono[k - 1] <= 0.0 and mono[k] > 0.0:
                trig = k
                break
        pts = []
        for px in range(ow - 8):
            idx = trig + int(px * (scope_win / float(ow - 8)))
            val = float(mono[min(idx, len(mono) - 1)])
            py = int(mid_y - val * (oh * 0.42))
            py = max(oy0 + 4, min(oy0 + oh - 4, py))
            pts.append((ox0 + 4 + px, py))
        if len(pts) > 1:
            draw.line(pts, fill=(0, 210, 245, 160), width=3)
            draw.line(pts, fill=(225, 255, 255, 250), width=1)

        # Far-Right: Smooth 48-Band Logarithmic Spectrum Analyzer (540x88)
        sx0, sy0, sw, sh = 1310, bar_top + 18, 550, 88
        draw.rounded_rectangle([sx0, sy0, sx0 + sw, sy0 + sh], radius=5, fill=(4, 10, 16, 220), outline=(70, 115, 145, 110), width=1)
        spec = np.abs(np.fft.rfft(mono * hann)) / (fft_n * 0.25)
        raw_mags = np.array([float(np.mean(spec[idx])) for idx in band_slices], dtype=np.float32)
        db = 20.0 * np.log10(np.maximum(raw_mags, 1e-5))
        norm_db = np.clip((db + 62.0) / 58.0, 0.0, 1.0)
        prev_mags = np.maximum(norm_db, prev_mags * 0.84)

        pitch = (sw - 14) / float(num_bars)
        bw = max(3, int(pitch * 0.72))
        for b in range(num_bars):
            bh = int(prev_mags[b] * (sh - 12))
            if bh <= 1:
                continue
            bx = int(sx0 + 7 + b * pitch)
            by = sy0 + sh - 6 - bh
            frac = b / float(num_bars - 1)
            rc = int(accent[0] * (1.0 - frac * 0.35) + 255 * frac * 0.35)
            gc = int(accent[1] * (1.0 - frac * 0.25) + 170 * frac * 0.25)
            bc = int(accent[2] * (1.0 - frac * 0.20) + 255 * frac * 0.20)
            draw.rectangle([bx, by, bx + bw, sy0 + sh - 6], fill=(rc, gc, bc, 215))
            draw.rectangle([bx, by, bx + bw, min(by + 2, sy0 + sh - 6)], fill=(255, 255, 255, 240))

        # --- Cinematic Intro Title (0.6s..4.0s) & Outro End Card (45.2s..49.2s) ---
        if 0.6 <= t_sec <= 4.2:
            a = 1.0
            if t_sec < 1.5:
                a = (t_sec - 0.6) / 0.9
            elif t_sec > 3.2:
                a = (4.2 - t_sec) / 1.0
            a = max(0.0, min(1.0, a))
            draw.rounded_rectangle(
                [w // 2 - 410, h // 2 - 78, w // 2 + 410, h // 2 + 64],
                radius=12,
                fill=(4, 8, 16, int(175 * a)),
                outline=(0, 230, 255, int(150 * a)),
                width=1,
            )
            draw.text((w // 2, h // 2 - 22), "REPLICANT PEAK  v1.2", fill=(240, 252, 255, int(255 * a)), font=font_hero, anchor="mm")
            draw.text((w // 2, h // 2 + 30), "2X OVERSAMPLED OTA  ·  DATTORRO REVERB  ·  60 WAVETABLES  ·  MOD MATRIX", fill=(0, 230, 255, int(245 * a)), font=font_sub, anchor="mm")

        if 45.2 <= t_sec <= 49.4:
            a = 1.0
            if t_sec < 46.2:
                a = (t_sec - 45.2) / 1.0
            elif t_sec > 48.5:
                a = (49.4 - t_sec) / 0.9
            a = max(0.0, min(1.0, a))
            draw.rounded_rectangle(
                [w // 2 - 400, h // 2 - 76, w // 2 + 400, h // 2 + 76],
                radius=12,
                fill=(4, 8, 16, int(195 * a)),
                outline=(155, 205, 255, int(160 * a)),
                width=1,
            )
            draw.text((w // 2, h // 2 - 24), "REPLICANT PEAK  v1.2", fill=(242, 252, 255, int(255 * a)), font=font_hero, anchor="mm")
            draw.text((w // 2, h // 2 + 22), "github.com/DanimanX/ReplicantPeak", fill=(0, 235, 255, int(250 * a)), font=font_sec, anchor="mm")
            draw.text((w // 2, h // 2 + 52), "Open Source (MIT)  ·  VST3 / CLAP / Standalone  ·  Linux / Windows / macOS", fill=(185, 210, 228, int(235 * a)), font=font_sub, anchor="mm")

        composited = Image.alpha_composite(frame_img, overlay).convert("RGB")
        proc.stdin.write(composited.tobytes())

        if frame_idx % 150 == 0 or frame_idx == total_frames - 1:
            pct = (frame_idx + 1) / total_frames * 100.0
            elapsed = time.time() - t_start
            spd = (frame_idx + 1) / max(0.01, elapsed)
            print(f"Progress: {pct:5.1f}% ({frame_idx+1}/{total_frames}) | {spd:.1f} fps | Elapsed: {elapsed:.1f}s")

    proc.stdin.close()
    rc = proc.wait()
    if rc != 0:
        raise RuntimeError(f"ffmpeg failed with exit code {rc}")
    size_mb = os.path.getsize(out_mp4) / (1024.0 * 1024.0)
    print(f"Done! Saved {out_mp4} ({size_mb:.2f} MiB) in {time.time() - t_start:.1f}s")


if __name__ == "__main__":
    if len(sys.argv) < 9:
        print("Usage: render_v12_video.py <asset_dir> <out_mp4> <panel_png> <s1> <s2> <s3> <s4> <s5>")
        sys.exit(1)
    render_video(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:9])
