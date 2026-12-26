#!/usr/bin/env python3
"""Cut the dish photos out of the printed menu pages and enhance them.

    python -I scripts/menu_photos.py <pages_dir> <crops_dir> [only-photo ...]

Reads seed/menu/menu.json: every photo names its page and a rough
box on it. The box is tightened to the plate (the largest
non-paper shape inside it) and cut; <crops_dir> gets the crop
as printed and a cleaned copy whose surroundings (arrows,
captions, line art) are painted the paper colour, the dish
itself untouched. The enhanced copy of the cleaned crop goes to seed/menu/photos/:
light non-local-means denoise, EDSR super-resolution (x2/x3/x4,
chosen so the long edge reaches about 1100 px), then a mild
unsharp mask. EDSR is a reconstruction model trained for
fidelity, not a generative one: it sharpens what is in the
photo and invents no new food. seed/menu/photo_map.csv records
page -> photo -> items -> files.

Needs OpenCV 4 with contrib (opencv-contrib-python-
headless<5) and the EDSR_x2/x3/x4 .pb models in
$SR_MODELS (default ~/tools/sr-models). With TensorFlow
installed the model runs there, on the NVIDIA GPU when CUDA
sees one (SR_BACKEND=opencv forces OpenCV's CPU engine).
Inference is tiled, so memory stays bounded.
"""
import csv
import json
import os
import sys
from pathlib import Path

import cv2
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
SEED = ROOT / "seed" / "menu"
MODELS = Path(os.environ.get("SR_MODELS", Path.home() / "tools" / "sr-models"))
TARGET_LONG_EDGE = 1100
MAX_LONG_EDGE = 1600
JPEG_QUALITY = 92


# Rough boxes are grown by this much (inside the printed page
# frame) before the plate is found: a neighbouring plate that
# falls inside is painted out, so generous is safe.
GROW = 14
FRAME = (212, 180, 1298, 1900)


def grown(box, exact=False):
    if exact:
        return tuple(box)
    x0, y0, x1, y1 = box
    return (max(FRAME[0], x0 - GROW), max(FRAME[1], y0 - GROW),
            min(FRAME[2], x1 + GROW), min(FRAME[3], y1 + GROW))


def plate_crop(img, box, pad=10):
    """The plate's tight crop, its surroundings painted paper.

    Returns (crop_as_printed, cleaned_crop, page_box). The plate
    is the largest shape that stands apart from the paper colour
    (the median of the box's outer ring); its convex outline,
    slightly grown and feathered, keeps every dish pixel as
    printed. Outside it, printed arrows, captions and lotus line
    art are replaced by the plain paper colour."""
    x0, y0, x1, y1 = box
    roi = img[y0:y1, x0:x1]
    lab = cv2.cvtColor(roi, cv2.COLOR_BGR2LAB).astype(np.float32)
    ring = np.concatenate([lab[:4].reshape(-1, 3), lab[-4:].reshape(-1, 3),
                           lab[:, :4].reshape(-1, 3), lab[:, -4:].reshape(-1, 3)])
    paper_lab = np.median(ring, axis=0)
    dist = np.linalg.norm(lab - paper_lab, axis=2)
    mask = (dist > 28).astype(np.uint8) * 255
    mask = cv2.morphologyEx(mask, cv2.MORPH_OPEN, np.ones((7, 7), np.uint8))
    mask = cv2.morphologyEx(mask, cv2.MORPH_CLOSE, np.ones((9, 9), np.uint8))
    n, labels, stats, _ = cv2.connectedComponentsWithStats(mask)
    i = 1 + int(np.argmax(stats[1:, cv2.CC_STAT_AREA]))
    pts = cv2.findNonZero((labels == i).astype(np.uint8))
    hull = cv2.convexHull(pts)
    keep = np.zeros(mask.shape, np.uint8)
    cv2.fillConvexPoly(keep, hull, 255)
    keep = cv2.dilate(keep, np.ones((7, 7), np.uint8))
    x, y, w, h = cv2.boundingRect(keep)
    cx0, cy0 = max(0, x - pad), max(0, y - pad)
    cx1, cy1 = min(roi.shape[1], x + w + pad), min(roi.shape[0], y + h + pad)
    alpha = cv2.GaussianBlur(keep.astype(np.float32) / 255.0, (0, 0), 2.0)[..., None]
    paper_bgr = cv2.cvtColor(paper_lab.reshape(1, 1, 3).astype(np.uint8),
                             cv2.COLOR_LAB2BGR).reshape(3).astype(np.float32)
    cleaned = (roi.astype(np.float32) * alpha + paper_bgr * (1 - alpha)).round().astype(np.uint8)
    page_box = (x0 + cx0, y0 + cy0, x0 + cx1, y0 + cy1)
    return roi[cy0:cy1, cx0:cx1].copy(), cleaned[cy0:cy1, cx0:cx1], page_box


_models = {}

# Tiled inference keeps memory bounded whatever the photo size
# (a whole 900 px crop at x2 once took the CPU path past 6 GB).
# Tiles overlap by MARGIN input pixels and only their centres
# are kept, so seams carry the full receptive context.
TILE = 256
MARGIN = 24


def _tf_model(scale):
    """The frozen EDSR graph in TensorFlow (GPU when present)."""
    import tensorflow as tf

    tf.config.experimental.enable_tensor_float_32_execution(False)
    graph_def = tf.compat.v1.GraphDef()
    graph_def.ParseFromString((MODELS / f"EDSR_x{scale}.pb").read_bytes())
    graph = tf.Graph()
    with graph.as_default():
        tf.compat.v1.import_graph_def(graph_def, name="")
    config = tf.compat.v1.ConfigProto()
    config.gpu_options.allow_growth = True
    session = tf.compat.v1.Session(graph=graph, config=config)
    inp = graph.get_tensor_by_name("IteratorGetNext:0")
    out = graph.get_tensor_by_name("NHWC_output:0")

    def run(tile):
        y = session.run(out, {inp: tile[None].astype(np.float32)})[0]
        return np.clip(np.rint(y), 0, 255).astype(np.uint8)

    return run


def _cv_model(scale):
    """The same graph through OpenCV's CPU engine (fallback)."""
    sr = cv2.dnn_superres.DnnSuperResImpl_create()
    sr.readModel(str(MODELS / f"EDSR_x{scale}.pb"))
    sr.setModel("edsr", scale)
    return sr.upsample


def backend():
    """'tf' (TensorFlow, on the GPU when one is visible) unless
    SR_BACKEND=opencv or TensorFlow is not installed."""
    if os.environ.get("SR_BACKEND") == "opencv":
        return "opencv"
    try:
        import tensorflow  # noqa: F401
    except ImportError:
        return "opencv"
    return "tf"


def edsr(img, scale):
    if scale not in _models:
        _models[scale] = _tf_model(scale) if backend() == "tf" else _cv_model(scale)
    run = _models[scale]
    h, w = img.shape[:2]
    out = np.zeros((h * scale, w * scale, 3), np.uint8)
    for ty in range(0, h, TILE):
        for tx in range(0, w, TILE):
            y0, x0 = max(0, ty - MARGIN), max(0, tx - MARGIN)
            y1, x1 = min(h, ty + TILE + MARGIN), min(w, tx + TILE + MARGIN)
            up = run(np.ascontiguousarray(img[y0:y1, x0:x1]))
            cy, cx = (ty - y0) * scale, (tx - x0) * scale
            th, tw = min(TILE, h - ty) * scale, min(TILE, w - tx) * scale
            out[ty * scale:ty * scale + th, tx * scale:tx * scale + tw] = up[cy:cy + th, cx:cx + tw]
    return out


def choose_scale(crop):
    long_edge = max(crop.shape[:2])
    for scale in (2, 3, 4):
        if long_edge * scale >= TARGET_LONG_EDGE:
            return scale
    return 4


def enhance(crop):
    scale = choose_scale(crop)
    den = cv2.fastNlMeansDenoisingColored(crop, None, 2, 2, 5, 15)
    up = edsr(den, scale)
    blur = cv2.GaussianBlur(up, (0, 0), 1.1)
    sharp = cv2.addWeighted(up, 1.45, blur, -0.45, 0)
    long_edge = max(sharp.shape[:2])
    if long_edge > MAX_LONG_EDGE:
        f = MAX_LONG_EDGE / long_edge
        sharp = cv2.resize(sharp, None, fx=f, fy=f, interpolation=cv2.INTER_AREA)
    return sharp, scale


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    pages_dir, crops_dir = Path(sys.argv[1]), Path(sys.argv[2])
    only = set(sys.argv[3:])
    data = json.loads((SEED / "menu.json").read_text(encoding="utf-8"))
    out_dir = SEED / "photos"
    out_dir.mkdir(parents=True, exist_ok=True)
    crops_dir.mkdir(parents=True, exist_ok=True)
    users = {}
    for cat in data["categories"]:
        for item in cat["items"]:
            users.setdefault(item["photo"], []).append(item["key"])
    unused = sorted(set(data["photos"]) - set(users))
    missing = sorted(set(users) - set(data["photos"]))
    if unused or missing:
        print(f"photo table mismatch: unused {unused}, missing {missing}", file=sys.stderr)
        return 1
    rows = []
    pages = {}
    for key, photo in data["photos"].items():
        page_file = data["pages"][photo["page"]]
        if page_file not in pages:
            pages[page_file] = cv2.imread(str(pages_dir / page_file))
        page = pages[page_file]
        crop, cleaned, box = plate_crop(page, grown(photo["box"], photo.get("exact", False)))
        crop_name = f"{key}.crop.png"
        out_name = f"{key}.jpg"
        if not only or key in only:
            cv2.imwrite(str(crops_dir / crop_name), crop)
            cv2.imwrite(str(crops_dir / f"{key}.cleaned.png"), cleaned)
            enhanced, scale = enhance(cleaned)
            cv2.imwrite(
                str(out_dir / out_name),
                enhanced,
                [cv2.IMWRITE_JPEG_QUALITY, JPEG_QUALITY,
                 cv2.IMWRITE_JPEG_SAMPLING_FACTOR, cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444],
            )
            print(f"{key}: {crop.shape[1]}x{crop.shape[0]} x{scale} -> "
                  f"{enhanced.shape[1]}x{enhanced.shape[0]}", flush=True)
        else:
            existing = cv2.imread(str(out_dir / out_name))
            enhanced, scale = existing, round(existing.shape[1] / crop.shape[1])
        rows.append({
            "page": page_file,
            "photo": key,
            "items": " ".join(users[key]),
            "crop_box": ",".join(str(v) for v in box),
            "crop_size": f"{crop.shape[1]}x{crop.shape[0]}",
            "scale": scale,
            "enhanced_file": f"seed/menu/photos/{out_name}",
            "enhanced_size": f"{enhanced.shape[1]}x{enhanced.shape[0]}",
            "crop_file": crop_name,
        })
    with open(SEED / "photo_map.csv", "w", newline="", encoding="utf-8") as fh:
        writer = csv.DictWriter(fh, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    print(f"{len(rows)} photos ({backend()}), map in seed/menu/photo_map.csv")
    return 0


if __name__ == "__main__":
    sys.exit(main())
