"""Turns what Table.gd and Photo.gd drew into the launcher's pictures, and makes the paper.
python art/finish.py <folder with the drawings>. Needs Pillow and NumPy."""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

raw = Path(sys.argv[1])
out = Path(__file__).parent.parent / 'src' / 'art'
picture = lambda name: Image.open(raw / f'{name}.png').convert('RGBA')

table = picture('Table').convert('RGB')
wide, high = table.size
table.resize((1680, 945), Image.LANCZOS).save(out / 'Table.webp', quality=82, method=6)
places = {}
for name in ('Lantern', 'Mug', 'Coins', 'Potion'):
    whole = picture(name)
    box = whole.getbbox()
    cut = whole.crop(box)
    cut.resize((cut.width * 3 // 4, cut.height * 3 // 4), Image.LANCZOS).save(out / f'{name}.webp', quality=88, method=6)
    # In percent of the window.
    places[name] = [round(100 * at, 3) for at in (box[0] / wide, box[1] / high, cut.width / wide, cut.height / high)]
(out / 'places.json').write_text(json.dumps(places, indent='\t') + '\n', newline='\n')

photo = picture('Photo0').convert('RGB')
photo.crop((0, 115, 1280, 757)).resize((1180, 592), Image.LANCZOS).save(out / 'Photo.webp', quality=84, method=6)
for name, size in (('Body', 200), ('Skull', 128)):
    whole = picture(name)
    cut = whole.crop(whole.getbbox())
    cut.thumbnail((size, size), Image.LANCZOS)
    cut.save(out / f'{name}.webp', quality=90, method=6)

# The paper, in squares of three pixels like everything else here.
rng = np.random.default_rng(4)
W, H = 600, 392
spots = Image.fromarray((rng.random((H // 28, W // 28)) * 255).astype('uint8')).resize((W, H), Image.BICUBIC)
fine = rng.normal(0, 2.2, (H, W))
tone = (np.asarray(spots) / 255 - 0.5) * 9 + fine
y, x = np.mgrid[0:H, 0:W]
edge = np.minimum.reduce([x, y, W - 1 - x, H - 1 - y])
tone -= 26 * np.exp(-edge / 9)
# Where it was folded.
tone += 7 * np.exp(-((y - H / 2 + 1.5) ** 2) / 2) - 13 * np.exp(-((y - H / 2) ** 2) / 3)
paper = np.stack([238 + tone, 222 + tone * 1.05, 190 + tone * 1.2], -1).clip(0, 255).astype('uint8')
def ragged(length):
    steps = np.repeat(rng.integers(0, 4, length // 5 + 1), 5)[:length]
    return steps + (rng.random(length) < 0.06)
mask = np.ones((H, W), bool)
mask &= (x >= ragged(H)[:, None]) & (W - 1 - x >= ragged(H)[:, None])
mask &= (y >= ragged(W)[None]) & (H - 1 - y >= ragged(W)[None])
sheet = np.dstack([paper, mask * 255]).astype('uint8')
Image.fromarray(sheet).resize((W * 3, H * 3), Image.NEAREST).save(out / 'Paper.webp', quality=80, method=6)
