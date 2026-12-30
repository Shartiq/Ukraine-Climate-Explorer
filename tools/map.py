"""Build offline map textures from local GeoJSON files. See README.md for sources."""
import math, json, re, sys, struct
from shapely.geometry import shape, box, Point
from shapely import union_all, make_valid
from PIL import Image, ImageDraw, ImageFilter
from pathlib import Path
D = Path(__file__).resolve().parents[1] / 'assets'
SOURCE = Path(sys.argv[1])
atlas = '--atlas-base' in sys.argv
W, H = (8192, 5120)
# Web Mercator overview bounds, shared with the runtime projection.
WEST, NORTH, SPAN = 16.3, 63.62, 36.5

if atlas:
    WEST -= SPAN / 8
    NORTH += SPAN * 0.625 / 8
    SPAN *= 1.25

def point(pt):
    x, y = pt[:2]
    return (round((x - WEST) * W / SPAN), round((NORTH - math.degrees(math.asinh(math.tan(math.radians(y))))) * W / SPAN))

def load(name):
    return json.load(open(SOURCE / (name + '.json'), encoding='utf8'))['features']
bounds = box(WEST - 0.1, 34 if atlas else 37, WEST + SPAN + 0.1, 57 if atlas else 55)

def pieces(g):
    if g.is_empty:
        return
    if hasattr(g, 'geoms'):
        for p in g.geoms:
            yield from pieces(p)
    else:
        yield g

def draw(d, g, fill=None, stroke=None, w=1):
    for o in pieces(g):
        if o.geom_type == 'Point':
            continue
        poly = o.geom_type == 'Polygon'
        coords = list(map(point, o.exterior.coords if poly else o.coords))
        if len(coords) < 2:
            continue
        if fill and poly:
            d.polygon(coords, fill=fill)
        if stroke:
            d.line(coords, fill=stroke, width=w, joint='curve')

def cut(g):
    if not g.is_valid:
        g = make_valid(g)
    return g.intersection(bounds)
land = union_all([cut(shape(f['geometry'])) for f in load('land')])
regions = [make_valid(shape(f['geometry'])) for f in load('ukr')]
ua = union_all(regions).intersection(land)
regions_named = list(zip([v['properties']['shapeName'] for v in load('ukr')], regions))
cities = re.findall('\\("([^"]+)", ([0-9.]+), ([0-9.]+)\\)', open(D.parent / 'src/data.rs', encoding='utf8').read())
covered = set()
for name, lat, lon in cities:
    inside = [label for label, g in regions_named if g.covers(Point(float(lon), float(lat)))]
    assert len(inside) == 1, (name, inside)
    covered.update(inside)
print(f"Validated {len(cities)} cities across {len(covered)} regions")
assert len(covered) == 27 and len(cities) >= 50
# Render the same geographic gutter as map::raster, without subdivision strokes.
if atlas:
    palettes = [
        "c3dff2 ecf1f6 f8fcff bacadd dee6ef e7eef4 b3d3ea 83bae1 a5bed5",
        "c5e0da eee9da fff8e7 cfc5ac e5dfcd f1ead8 b0cdc2 7cb5ae c8b699",
        "0b1d32 0e1520 1a3046 2d3e53 16202e 223950 234460 366b96 4c6b86",
        "1d1c35 181521 37283f 372a44 201b2a 403049 403a54 625880 705781",
    ]
    layer = Image.new("P", (W,H), 0)
    painter = ImageDraw.Draw(layer)
    draw(painter, land, 1)
    for f in load("admin_0_boundary_lines_land"):
        draw(painter, cut(shape(f["geometry"])), stroke=3, w=5)
    draw(painter, ua, 2)
    for dataset, colour, width in [("roads",4,2), ("rivers_lake_centerlines",6,4)]:
        for f in load(dataset):
            g = shape(f["geometry"])
            if not g.intersects(bounds) or f["properties"].get("type") == "Ferry":
                continue
            g = cut(g)
            draw(painter, g, stroke=colour, w=width)
            inner = 3 if colour == 4 else (6 if f["properties"]["scalerank"] < 6 else 4)
            draw(painter, g.intersection(ua), stroke=colour+1, w=inner)
    for f in load("lakes"):
        if "kakhov" not in str(f["properties"].get("name")).lower():
            draw(painter, cut(shape(f["geometry"])), 0)
    draw(painter, ua.simplify(0.004), stroke=8, w=8)
    for i, colours in enumerate(palettes):
        layer.putpalette(bytes.fromhex(colours))
        base = layer.convert("RGB").resize((4096,2560), Image.Resampling.BOX)
        base.resize((2048,1280), Image.Resampling.BOX).save(D / f"base{i}map.png")
        for j in range(4):
            x, y = j%2*2048, j//2*1280
            base.crop((x,y,x+2048,y+1280)).save(D / f"base{i}q{j}.png")
    sys.exit()

# Each ring is a little-endian vertex count followed by (longitude,
# latitude) pairs in signed microdegrees. Preserve the unsimplified outline.
with (D / 'ukraine.bin').open('wb') as stream:
    # Natural Earth generalizes the coast (including the Dnipro delta).
    # Allow 0.0015 degrees on that layer only, never across a national border.
    outline = union_all(regions).intersection(land.buffer(0.0015, quad_segs=2))
    for polygon in pieces(outline):
        if polygon.geom_type != 'Polygon':
            continue
        for ring in [polygon.exterior, *polygon.interiors]:
            stream.write(struct.pack('<I', len(ring.coords)))
            for x, y, *_ in ring.coords:
                stream.write(struct.pack('<ii', round(x * 1e6), round(y * 1e6)))
if '--border-only' in sys.argv:
    for name, lat, lon in cities:
        assert outline.covers(Point(float(lon), float(lat))), name
    print("Bounds",outline.bounds,"area",outline.area)
    sys.exit()
im = Image.new('RGB', (W, H), '#0b1928')
d = ImageDraw.Draw(im)
draw(d, land, '#101318')
for f in load('admin_0_boundary_lines_land'):
    draw(d, cut(shape(f['geometry'])), stroke='#36404b', w=5)
draw(d, ua, '#1d2936')
for f in load('roads'):
    if f['properties']['type'] == 'Ferry':
        continue
    g = shape(f['geometry'])
    if not g.intersects(bounds):
        continue
    g = cut(g)
    draw(d, g, stroke='#1d222a', w=2)
    draw(d, g.intersection(ua), stroke='#364758', w=3)
for f in load('rivers_lake_centerlines'):
    g = cut(shape(f['geometry']))
    draw(d, g, stroke='#234869', w=4)
    draw(d, g.intersection(ua), stroke='#3d769f', w=6 if f['properties']['scalerank'] < 6 else 4)
for f in load('lakes'):
    if 'kakhov' in str(f['properties'].get('name')).lower():
        continue
    draw(d, cut(shape(f['geometry'])), '#245373')
for g in regions:
    draw(d, g.boundary.intersection(land), stroke='#637a8e', w=5)
draw(d, ua.simplify(0.004), stroke='#a1b7c8', w=8)
im = im.resize((4096, 2560), Image.Resampling.LANCZOS)
for i in range(4):
    x = i % 2 * 2048
    y = i // 2 * 1280
    im.crop((x, y, x + 2048, y + 1280)).save(D / f'ua{i}.png')
im = im.resize((2048, 1280), Image.Resampling.LANCZOS)
im.save(D / 'map.png')
im.resize((720, 450)).filter(ImageFilter.GaussianBlur(10)).save(D / 'blur.png')
