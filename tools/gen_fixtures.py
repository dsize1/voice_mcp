#!/usr/bin/env python3
"""生成 B5c 音频 fixtures（确定性、无模型、无第三方依赖）。

用法：
  python tools/gen_fixtures.py            # 重新生成
  python tools/gen_fixtures.py --check    # 只校验（CI 用；不允许漂移）

输出：tools/fixtures/*.wav（16-bit PCM）。所有信号都是**合成**的，不含真人音频。
"""

from __future__ import annotations

import argparse
import hashlib
import io
import math
import struct
import sys
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "tools" / "fixtures"


def lcg(seed: int):
    x = seed & 0xFFFFFFFF

    def nxt() -> float:
        nonlocal x
        x = (x * 1_664_525 + 1_013_904_223) & 0xFFFFFFFF
        return ((x >> 16) / 32768.0) - 1.0

    return nxt


def s16(v: float) -> bytes:
    v = max(-1.0, min(1.0, v))
    return struct.pack("<h", int(round(v * 32767)))


def write_wav(sr: int, channels: int, frames: list[tuple[float, ...]]) -> bytes:
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(channels)
        w.setsampwidth(2)
        w.setframerate(sr)
        for fr in frames:
            for v in fr:
                w.writeframes(s16(v))
    return buf.getvalue()


def normalize(frames: list[tuple[float, ...]], peak: float = 0.2):
    m = max((abs(v) for fr in frames for v in fr), default=1.0) or 1.0
    k = peak / m
    return [tuple(v * k for v in fr) for fr in frames]


def tones(sr: int, secs: float, freqs: list[float], noise: float, seed: int):
    n = int(sr * secs)
    rnd = lcg(seed)
    frames = []
    for i in range(n):
        t = i / sr
        v = sum((0.2 / (k + 1)) * math.sin(2 * math.pi * f * t) for k, f in enumerate(freqs))
        frames.append((v + noise * rnd(),))
    return normalize(frames)


def build() -> dict[str, bytes]:
    out: dict[str, bytes] = {}

    # 1) 1 kHz 纯音（16 k）：带宽估计应低置信
    out["sine_1k_16k.wav"] = write_wav(
        16_000, 1, tones(16_000, 0.5, [1_000.0], 0.0, 1)
    )

    # 2) 静音（16 k）
    out["silence_16k.wav"] = write_wav(16_000, 1, [(0.0,)] * 8_000)

    # 3) 白噪（16 k，确定性）
    rnd = lcg(42)
    out["noise_16k.wav"] = write_wav(
        16_000, 1, [(0.05 * rnd(),) for _ in range(8_000)]
    )

    # 4) 原生 48 k：内容到 20 kHz（不应判上采样）
    out["native_48k.wav"] = write_wav(
        48_000,
        1,
        tones(48_000, 1.0, [300.0, 700.0, 1_500.0, 3_000.0, 14_000.0, 20_000.0], 0.001, 7),
    )
    # 5) 48 k 但内容只到 7 kHz（等价 16 k 上采样后的频谱签名）
    out["bandlimited_48k.wav"] = write_wav(
        48_000,
        1,
        tones(48_000, 1.0, [300.0, 700.0, 1_500.0, 3_000.0, 5_000.0, 7_000.0], 1e-4, 11),
    )
    # 6) 44.1 k 立体声（左 1 k / 右 2 k）：解码下混 + 重采样
    n = int(44_100 * 0.4)
    frames = []
    for i in range(n):
        t = i / 44_100
        frames.append((0.2 * math.sin(2 * math.pi * 1_000 * t),
                       0.2 * math.sin(2 * math.pi * 2_000 * t)))
    out["stereo_44k.wav"] = write_wav(44_100, 2, frames)

    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="只校验已有文件与生成结果一致")
    args = ap.parse_args(argv)

    files = build()
    OUT.mkdir(parents=True, exist_ok=True)

    if args.check:
        bad = []
        for name, data in files.items():
            p = OUT / name
            if not p.is_file():
                print(f"MISSING {name}")
                bad.append(name)
                continue
            cur = p.read_bytes()
            if cur != data:
                print(f"DIFF    {name} (sha256 {hashlib.sha256(cur).hexdigest()[:12]} != {hashlib.sha256(data).hexdigest()[:12]})")
                bad.append(name)
            else:
                print(f"OK      {name}  {len(data)} bytes")
        if bad:
            print(f"FAIL: {len(bad)} fixture(s) 与生成脚本不一致；跑 `python tools/gen_fixtures.py` 重生成")
            return 1
        print(f"fixtures: {len(files)}/{len(files)} OK")
        return 0

    for name, data in files.items():
        (OUT / name).write_bytes(data)
        print(f"wrote {name}  {len(data)} bytes  sha256={hashlib.sha256(data).hexdigest()[:12]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
