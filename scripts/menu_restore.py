#!/usr/bin/env python3
"""Second-pass restoration for the dish photos the first pass
left soft (very small printed crops).

    python -I scripts/menu_restore.py <crops_dir> <photo-key> ...

Takes each photo's cleaned crop (<crops_dir>/<key>.cleaned.png,
written by menu_photos.py) and runs Real-ESRGAN x4 on the GPU:
a restoration network that rebuilds fine texture (crust,
grain, char) on the same photo. It keeps the dish, plate and
composition as printed; it is not a generator and cannot
swap the food. Last, the flat paper around the plate is set
to one exact cream (#FDF8EC) so every photo sits seamlessly on
the homepage's paper panels; the dish is never touched
(`--flatten <key> ...` re-runs only that step). The result is blended with a little of the
fidelity (EDSR) result to stay natural, sized to a long edge
of 1400 px, and written over seed/menu/photos/<key>.jpg.
seed/menu/restore_log.csv records which photos took this pass.

Needs torch with CUDA and RealESRGAN_x4plus.pth in
$SR_MODELS/realesrgan (default ~/tools/sr-models).
"""
import csv
import os
import sys
from pathlib import Path

import cv2
import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
import menu_photos  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
SEED = ROOT / "seed" / "menu"
MODELS = Path(os.environ.get("SR_MODELS", Path.home() / "tools" / "sr-models"))
LONG_EDGE = 1400
GAN_WEIGHT = float(os.environ.get("RESTORE_GAN_WEIGHT", "0.8"))
TILE, PAD = 192, 16


class RDB(nn.Module):
    def __init__(self, f=64, g=32):
        super().__init__()
        self.conv1 = nn.Conv2d(f, g, 3, 1, 1)
        self.conv2 = nn.Conv2d(f + g, g, 3, 1, 1)
        self.conv3 = nn.Conv2d(f + 2 * g, g, 3, 1, 1)
        self.conv4 = nn.Conv2d(f + 3 * g, g, 3, 1, 1)
        self.conv5 = nn.Conv2d(f + 4 * g, f, 3, 1, 1)
        self.lrelu = nn.LeakyReLU(0.2, True)

    def forward(self, x):
        x1 = self.lrelu(self.conv1(x))
        x2 = self.lrelu(self.conv2(torch.cat((x, x1), 1)))
        x3 = self.lrelu(self.conv3(torch.cat((x, x1, x2), 1)))
        x4 = self.lrelu(self.conv4(torch.cat((x, x1, x2, x3), 1)))
        x5 = self.conv5(torch.cat((x, x1, x2, x3, x4), 1))
        return x5 * 0.2 + x


class RRDB(nn.Module):
    def __init__(self, f=64):
        super().__init__()
        self.rdb1, self.rdb2, self.rdb3 = RDB(f), RDB(f), RDB(f)

    def forward(self, x):
        return self.rdb3(self.rdb2(self.rdb1(x))) * 0.2 + x


class RRDBNet(nn.Module):
    def __init__(self, f=64, blocks=23):
        super().__init__()
        self.conv_first = nn.Conv2d(3, f, 3, 1, 1)
        self.body = nn.Sequential(*[RRDB(f) for _ in range(blocks)])
        self.conv_body = nn.Conv2d(f, f, 3, 1, 1)
        self.conv_up1 = nn.Conv2d(f, f, 3, 1, 1)
        self.conv_up2 = nn.Conv2d(f, f, 3, 1, 1)
        self.conv_hr = nn.Conv2d(f, f, 3, 1, 1)
        self.conv_last = nn.Conv2d(f, 3, 3, 1, 1)
        self.lrelu = nn.LeakyReLU(0.2, True)

    def forward(self, x):
        feat = self.conv_first(x)
        feat = feat + self.conv_body(self.body(feat))
        feat = self.lrelu(self.conv_up1(F.interpolate(feat, scale_factor=2, mode="nearest")))
        feat = self.lrelu(self.conv_up2(F.interpolate(feat, scale_factor=2, mode="nearest")))
        return self.conv_last(self.lrelu(self.conv_hr(feat)))


def load_model():
    state = torch.load(MODELS / "realesrgan" / "RealESRGAN_x4plus.pth",
                       map_location="cpu", weights_only=True)
    net = RRDBNet()
    net.load_state_dict(state.get("params_ema", state), strict=True)
    return net.eval().half().cuda()


@torch.inference_mode()
def esrgan(net, bgr):
    rgb = bgr[..., ::-1].astype(np.float32) / 255.0
    h, w = rgb.shape[:2]
    out = np.zeros((h * 4, w * 4, 3), np.float32)
    for ty in range(0, h, TILE):
        for tx in range(0, w, TILE):
            y0, x0 = max(0, ty - PAD), max(0, tx - PAD)
            y1, x1 = min(h, ty + TILE + PAD), min(w, tx + TILE + PAD)
            t = torch.from_numpy(np.ascontiguousarray(rgb[y0:y1, x0:x1].transpose(2, 0, 1)))
            y = net(t[None].half().cuda()).float().clamp(0, 1)[0].cpu().numpy().transpose(1, 2, 0)
            cy, cx = (ty - y0) * 4, (tx - x0) * 4
            th, tw = min(TILE, h - ty) * 4, min(TILE, w - tx) * 4
            out[ty * 4:ty * 4 + th, tx * 4:tx * 4 + tw] = y[cy:cy + th, cx:cx + tw]
    return np.clip(out[..., ::-1] * 255.0 + 0.5, 0, 255).astype(np.uint8)


PAPER = (236, 248, 253)  # BGR of #FDF8EC, the homepage's paper


def flatten_paper(img, tol=9.0):
    """Sets the flat paper around the plate to exactly PAPER.

    Only pixels joined to the photo's border and within a small
    colour distance of the border's median paper are changed
    (feathered), so the dish itself is never touched."""
    h, w = img.shape[:2]
    lab = cv2.cvtColor(img, cv2.COLOR_BGR2LAB).astype(np.float32)
    ring = np.concatenate([lab[:6].reshape(-1, 3), lab[-6:].reshape(-1, 3),
                           lab[:, :6].reshape(-1, 3), lab[:, -6:].reshape(-1, 3)])
    paper = np.median(ring, axis=0)
    near = (np.linalg.norm(lab - paper, axis=2) < tol).astype(np.uint8)
    near = cv2.morphologyEx(near, cv2.MORPH_OPEN, np.ones((5, 5), np.uint8))
    count, labels = cv2.connectedComponents(near)
    border = set(np.unique(np.concatenate([labels[0], labels[-1], labels[:, 0], labels[:, -1]])))
    border.discard(0)
    mask = np.isin(labels, list(border)).astype(np.float32)
    mask = cv2.erode(mask, np.ones((3, 3), np.uint8))
    mask = cv2.GaussianBlur(mask, (0, 0), 2.0)[..., None]
    target = np.empty_like(img, dtype=np.float32)
    target[:] = PAPER
    return np.clip(img * (1 - mask) + target * mask + 0.5, 0, 255).astype(np.uint8)


def restore(net, crop):
    gan = esrgan(net, crop)
    fid = menu_photos.edsr(cv2.fastNlMeansDenoisingColored(crop, None, 2, 2, 5, 15), 4)
    mixed = cv2.addWeighted(gan, GAN_WEIGHT, fid, 1.0 - GAN_WEIGHT, 0)
    f = LONG_EDGE / max(mixed.shape[:2])
    if f < 1:
        mixed = cv2.resize(mixed, None, fx=f, fy=f, interpolation=cv2.INTER_AREA)
    return flatten_paper(mixed)


def main():
    if len(sys.argv) >= 2 and sys.argv[1] == "--flatten":
        # Re-flatten finished photos in place (no restoration).
        for key in sys.argv[2:]:
            path = SEED / "photos" / f"{key}.jpg"
            img = flatten_paper(cv2.imread(str(path)))
            cv2.imwrite(str(path), img, [cv2.IMWRITE_JPEG_QUALITY, 92, cv2.IMWRITE_JPEG_SAMPLING_FACTOR,
                                         cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444])
            print(f"{key}: paper flattened")
        return
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    crops, keys = Path(sys.argv[1]), sys.argv[2:]
    out_dir = Path(os.environ.get("RESTORE_OUT", SEED / "photos"))
    out_dir.mkdir(parents=True, exist_ok=True)
    net = load_model()
    log = SEED / "restore_log.csv"
    done = {}
    if log.exists() and out_dir == SEED / "photos":
        done = {r["photo"]: r for r in csv.DictReader(log.open())}
    for key in keys:
        crop = cv2.imread(str(crops / f"{key}.cleaned.png"))
        if crop is None:
            sys.exit(f"no cleaned crop for {key}")
        img = restore(net, crop)
        cv2.imwrite(str(out_dir / f"{key}.jpg"), img,
                    [cv2.IMWRITE_JPEG_QUALITY, 92, cv2.IMWRITE_JPEG_SAMPLING_FACTOR,
                     cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444])
        done[key] = {"photo": key, "crop_size": f"{crop.shape[1]}x{crop.shape[0]}",
                     "method": f"Real-ESRGAN x4 ({GAN_WEIGHT:.2f}) + EDSR x4",
                     "output_size": f"{img.shape[1]}x{img.shape[0]}"}
        print(f"{key}: {crop.shape[1]}x{crop.shape[0]} -> {img.shape[1]}x{img.shape[0]}")
    if out_dir == SEED / "photos":
        with log.open("w", newline="") as fh:
            w = csv.DictWriter(fh, ["photo", "crop_size", "method", "output_size"])
            w.writeheader()
            for k in sorted(done):
                w.writerow(done[k])


if __name__ == "__main__":
    main()
