"""Draws the README artwork from the app's own star positions and font.
Needs: pip install fonttools brotli, and Node. Run from the project folder."""
import json, random, subprocess
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

shape = json.loads(subprocess.check_output(["node", "--input-type=module", "-e",
    "import('./ui/sky.js').then(m=>console.log(JSON.stringify(m.SHAPES.starlite)))"]))
fonts = {}
def text(s, x, y, size, weight, fill, anchor="start", track=0):
    if weight not in fonts: fonts[weight] = instantiateVariableFont(TTFont("ui/fonts/instrument-sans.woff2"), {"wght": weight})
    f = fonts[weight]; gs, cmap, k = f.getGlyphSet(), f.getBestCmap(), size / f["head"].unitsPerEm
    names = [cmap[ord(c)] for c in s]; wide = sum(gs[n].width * k + track for n in names)
    x -= wide / 2 if anchor == "middle" else 0; pen = SVGPathPen(gs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    for n in names: gs[n].draw(TransformPen(pen, (k, 0, 0, -k, x, y))); x += gs[n].width * k + track
    return f'<path fill="{fill}" d="{pen.getCommands()}"/>'

W, H, r = 1280, 440, random.Random(8)
cx, cy, u = 960, 220, 292
pts = [(cx + p[0] * u, cy + p[1] * u) for p in shape["p"]]
rank = {shape["l"][0][0]: 0}
for a, b in shape["l"]: rank.setdefault(b, rank.setdefault(a, 0) + 1)
mag = [.9,.5,.6,.3,.45,.35,.8,.3,.45,.4,.3,.7,.3,.5,.35,.6,.3,.6,.4,.25,.55,.2]
o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" role="img" aria-label="Starlite, a launcher for Roblox on Windows 10 and 11">',
'''<defs><radialGradient id="g"><stop offset="0" stop-color="#c9dbff" stop-opacity=".95"/><stop offset=".1" stop-color="#c9dbff" stop-opacity=".5"/><stop offset=".3" stop-color="#c9dbff" stop-opacity=".14"/><stop offset="1" stop-color="#c9dbff" stop-opacity="0"/></radialGradient><clipPath id="c"><rect width="1280" height="440" rx="18"/></clipPath></defs>
<style>@media (prefers-reduced-motion:no-preference){.s{animation:s .7s cubic-bezier(.16,1,.3,1) both}.l{stroke-dasharray:1;animation:l .5s ease-out both}}
@keyframes s{from{opacity:.12;transform:scale(.3)}40%{transform:scale(1.7)}}@keyframes l{from{stroke-dashoffset:1}to{stroke-dashoffset:0}}.s{transform-box:fill-box;transform-origin:center}</style>
<g clip-path="url(#c)"><rect width="1280" height="440" fill="#080a10"/><g fill="none" stroke="#c9dbff" stroke-opacity=".07">''']
o += [f'<circle cx="1110" cy="-130" r="{i * 97}"/>' for i in range(2, 11)]
import math
o += [f'<path d="M{1110 + math.cos(a) * 194:.0f} {-130 + math.sin(a) * 194:.0f}L{1110 + math.cos(a) * 1300:.0f} {-130 + math.sin(a) * 1300:.0f}"/>' for a in [.25 + i * .24 for i in range(12)]]
o.append('</g>')
for _ in range(120):
    x, y = r.random() * W, r.random() * H
    if 60 < x < 640 and 120 < y < 320: continue
    o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{.4 + r.random() ** 5 * 1.4:.1f}" fill="{"#ecd3ae" if r.random() > .84 else "#c9dbff"}" opacity="{.2 + r.random() * .4:.2f}"/>')
for a, b in shape["l"]:
    (x, y), (X, Y) = pts[a], pts[b]; d = math.hypot(X - x, Y - y); gx, gy = (X - x) / d * 9, (Y - y) / d * 9
    o.append(f'<path class="l" pathLength="1" style="animation-delay:{.55 + rank[b] * .11:.2f}s" stroke="#c9dbff" stroke-opacity=".45" d="M{x + gx:.1f} {y + gy:.1f}L{X - gx:.1f} {Y - gy:.1f}"/>')
for i, (x, y) in enumerate(pts):
    R = 1.5 + mag[i] * 2.3
    o.append(f'<g class="s" style="animation-delay:{.3 + rank[i] * .11:.2f}s"><circle cx="{x:.1f}" cy="{y:.1f}" r="{R * 7:.1f}" fill="url(#g)"/><circle cx="{x:.1f}" cy="{y:.1f}" r="{R:.1f}" fill="#f4f7ff"/></g>')
o += [text("Starlite", 76, 232, 116, 600, "#e8ebf2", track=-3), text("A launcher for Roblox on Windows 10 and 11", 82, 286, 25, 400, "#a3aec2"), '</g></svg>']
open("docs/banner.svg", "w").write("\n".join(o))

def button(file, label, w):
    open(file, "w").write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} 56" width="{w}" height="56" role="img" aria-label="{label}"><rect width="{w}" height="56" rx="11" fill="#c9dbff"/><rect x=".5" y=".5" width="{w - 1}" height="55" rx="10.5" fill="none" stroke="#7d93bd"/>{text(label, w / 2, 34.5, 18.5, 600, "#0a1020", "middle")}</svg>')
button("docs/download.svg", "Download Starlite", 236)
button("docs/download-zip.svg", "Download the .zip file", 262)
