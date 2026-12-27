// The star field and the constellation. Draws only while something is moving.
// Each shape has 22 stars. Links list the order light travels in.
const chain = (...n) => n.slice(1).map((x, i) => [n[i], x]);
export const SHAPES = {
  starlite: {
    p: [[.30,-.40],[.14,-.47],[-.06,-.46],[-.23,-.37],[-.30,-.22],[-.22,-.08],[-.05,0],[.13,.06],[.27,.15],[.31,.30],[.21,.42],[.03,.48],[-.16,.46],[-.30,.37],
      [-.01,-.67],[-.52,-.17],[-.03,-.22],[.50,-.31],[.53,.36],[.07,.68],[-.50,.45],[.33,-.10]],
    l: [...chain(0,1,2,3,4,5,6,7,8,9,10,11,12,13),[2,14],[4,15],[6,16],[0,17],[9,18],[11,19],[13,20],[7,21]],
  },
  swan: {
    p: [[-.02,-.62],[-.03,-.42],[0,-.20],[.02,0],[.05,.20],[.08,.40],[.10,.58],[-.14,-.19],[-.28,-.13],[-.41,-.02],[-.54,.13],[.14,-.22],[.28,-.20],[.42,-.12],[.55,.01],
      [-.33,.12],[-.17,.10],[.36,.08],[.19,.09],[-.16,-.54],[.12,-.56],[.22,.66]],
    l: [...chain(0,1,2,3,4,5,6),[2,7],...chain(7,8,9,10),[2,11],...chain(11,12,13,14),[9,15],[15,16],[16,3],[13,17],[17,18],[18,3],[1,19],[1,20],[6,21]],
  },
  crown: {
    p: [[-.42,.33],[-.21,.41],[0,.44],[.21,.41],[.42,.33],[-.50,-.18],[-.36,.06],[-.24,-.28],[-.12,.03],[0,-.42],[.12,.03],[.24,-.28],[.36,.06],[.50,-.18],
      [0,.22],[-.20,.21],[.20,.21],[0,-.62],[-.27,-.46],[.27,-.46],[-.56,-.35],[.56,-.35]],
    l: [[2,1],[1,0],[2,3],[3,4],[0,5],[4,13],...chain(5,6,7,8,9),...chain(13,12,11,10,9),[2,14],[1,15],[3,16],[9,17],[7,18],[11,19],[5,20],[13,21]],
  },
  fox: {
    p: [[-.42,-.58],[-.20,-.28],[0,-.21],[.20,-.28],[.42,-.58],[.47,-.20],[.42,.08],[.24,.30],[.09,.47],[0,.56],[-.09,.47],[-.24,.30],[-.42,.08],[-.47,-.20],
      [-.20,.01],[.20,.01],[-.10,.22],[.10,.22],[-.35,-.35],[.35,-.35],[-.29,.14],[.29,.14]],
    l: [...chain(9,10,11,12,13,0,1,2),...chain(9,8,7,6,5,4,3,2),[9,16],[16,14],[9,17],[17,15],[1,18],[3,19],[12,20],[6,21]],
  },
};

export const ease = {
  out: t => 1 - Math.pow(1 - t, 4),
  in: t => t * t * t * t,
  inOut: t => t < .5 ? 8 * t ** 4 : 1 - Math.pow(-2 * t + 2, 4) / 2,
};

export class Sky {
  constructor(canvas) {
    this.c = canvas; this.g = canvas.getContext('2d');
    this.v = { expand: 0, field: 1, con: 1, cx: .765, cy: .5, size: .56, flare: 0, sweep: -1, quiet: 1 };
    this.pace = 1; this.rgb = '201,219,255';
    this.stars = SHAPES.starlite.p.map(p => ({ p: [...p], mag: .5, amount: 1, lit: 1, pulse: 0 }));
    this.link('starlite', 1);
    this.tweens = new Map(); this.reduced = false; this.prev = 0;
    let s = 41; const r = () => (s = s * 16807 % 2147483647) / 2147483647;
    this.field = Array.from({ length: 190 }, () => ({ x: r(), y: r(), m: .25 + r() ** 5 * 1.5, warm: r() > .84 }));
    this.glow = document.createElement('canvas'); this.glow.width = this.glow.height = 128;
    this.tint(this.rgb);
    new ResizeObserver(() => this.resize()).observe(canvas); this.resize();
  }
  link(shape, on) {
    const links = SHAPES[shape].l, rank = {}; rank[links[0][0]] = 0;
    links.forEach(([a, b]) => { rank[a] ??= 0; rank[b] ??= rank[a] + 1; });
    this.rank = this.stars.map((_, i) => rank[i] ?? 0); this.far = Math.max(...this.rank) + 2;
    this.links = links.map(l => ({ l, on })); this.shape = shape;
  }
  // Stars drift to their new places, then the lines draw in.
  reshape(shape, ms = 900) {
    if (shape === this.shape) return;
    this.link(shape, ms ? 0 : 1);
    SHAPES[shape].p.forEach((p, i) => { this.to(this.stars[i].p, 0, p[0], ms, ease.inOut); this.to(this.stars[i].p, 1, p[1], ms, ease.inOut); });
    if (ms) this.links.forEach((l, i) => this.to(l, 'on', 1, 420, ease.out, ms * .8 + this.rank[l.l[1]] * 30));
  }
  tint(rgb) {
    this.rgb = rgb; this.color = `rgb(${rgb})`;
    const gg = this.glow.getContext('2d'), gr = gg.createRadialGradient(64, 64, 0, 64, 64, 64);
    [[0, .95], [.08, .55], [.25, .16], [.55, .035], [1, 0]].forEach(([o, a]) => gr.addColorStop(o, `rgba(${rgb},${a})`));
    gg.clearRect(0, 0, 128, 128); gg.fillStyle = gr; gg.fillRect(0, 0, 128, 128);
    if (this.w) this.wake();
  }
  resize() {
    const d = devicePixelRatio || 1; this.w = innerWidth; this.h = innerHeight;
    this.c.width = this.w * d; this.c.height = this.h * d; this.g.setTransform(d, 0, 0, d, 0, 0); this.draw();
  }
  // Animates obj[key]. A newer tween on the same key takes over from an older one.
  to(obj, key, end, ms, fn = ease.out, delay = 0) {
    if (this.reduced && key !== 'con' && key !== 'field') { ms = 0; delay = 0; }
    ms *= this.pace; delay *= this.pace;
    return new Promise(done => {
      let m = this.tweens.get(obj); if (!m) this.tweens.set(obj, m = new Map());
      m.get(key)?.done();
      m.set(key, { from: null, end, ms, fn, start: performance.now() + delay, done });
      this.wake();
    });
  }
  wake() { this.raf ??= requestAnimationFrame(t => this.tick(t)); }
  tick(t) {
    this.raf = null;
    for (const [obj, m] of this.tweens) {
      for (const [k, w] of m) {
        if (t < w.start) continue;
        w.from ??= obj[k];
        const q = w.ms ? Math.min(1, (t - w.start) / w.ms) : 1;
        obj[k] = w.from + (w.end - w.from) * w.fn(q);
        if (q === 1) { m.delete(k); w.done(); }
      }
      if (!m.size) this.tweens.delete(obj);
    }
    this.draw();
    if (this.tweens.size) this.wake();
  }
  spot(x, y, r, a) { if (a <= .003) return; this.g.globalAlpha = Math.min(1, a); this.g.drawImage(this.glow, x - r, y - r, r * 2, r * 2); }
  draw() {
    const { g, w, h, v } = this, cx = w / 2, cy = h / 2, e = v.expand, de = e - this.prev; this.prev = e;
    g.globalAlpha = 1; g.fillStyle = '#080a10'; g.fillRect(0, 0, w, h);
    if (e > .001) {
      // Declination circles and hour lines, as on a printed star chart.
      const px = w * .86, py = -h * .28; g.lineWidth = 1; g.strokeStyle = this.color; g.globalAlpha = .05 * v.field * e;
      g.beginPath();
      for (let i = 2; i < 9; i++) { const r = h * .22 * i * e; g.moveTo(px + r, py); g.arc(px, py, r, 0, 7); }
      for (let i = 0; i < 12; i++) { const a = .25 + i * .24; g.moveTo(px + Math.cos(a) * h * .44 * e, py + Math.sin(a) * h * .44 * e); g.lineTo(px + Math.cos(a) * h * 2 * e, py + Math.sin(a) * h * 2 * e); }
      g.stroke();
      for (const s of this.field) {
        const dx = s.x * w - cx, dy = s.y * h - cy, x = cx + dx * e, y = cy + dy * e;
        g.globalAlpha = Math.min(1, (.16 + s.m * .4)) * v.field * Math.min(1, e * 2) * (s.x > .17 && s.x < .57 ? 1 - v.quiet : 1);
        g.fillStyle = g.strokeStyle = s.warm ? '#ecd3ae' : this.color;
        if (Math.abs(de) > .002) { g.lineWidth = s.m * 1.1; g.beginPath(); g.moveTo(x, y); g.lineTo(x - dx * de * 2.4, y - dy * de * 2.4); g.stroke(); }
        else { g.beginPath(); g.arc(x, y, s.m, 0, 7); g.fill(); }
      }
    }
    if (v.con > .003 && e > .001) this.constellation(cx, cy, e);
    if (v.flare > .003) { this.spot(cx, cy, 30 + 210 * v.flare, v.flare); g.globalAlpha = Math.min(1, v.flare * 2); g.fillStyle = '#fff'; g.beginPath(); g.arc(cx, cy, 1 + 2.6 * v.flare, 0, 7); g.fill(); }
    g.globalAlpha = 1;
  }
  constellation(mx, my, e) {
    const { g, v } = this, u = Math.min(this.w * .75, this.h) * v.size;
    const at = p => [mx + (this.w * v.cx + p[0] * u - mx) * e, my + (this.h * v.cy + p[1] * u - my) * e];
    const pts = this.stars.map(s => at(s.p));
    g.lineWidth = 1; g.strokeStyle = this.color;
    this.links.forEach(({ l: [a, b], on }) => {
      if (on <= 0) return;
      const [x, y] = pts[a], [X, Y] = pts[b], len = Math.hypot(X - x, Y - y) || 1, gap = Math.min(9, len * .3);
      const ux = (X - x) / len, uy = (Y - y) / len, L = (len - gap * 2) * on;
      const near = v.sweep < 0 ? 0 : Math.max(0, 1 - Math.abs(v.sweep * this.far - this.rank[a] - 1) / 2.4);
      g.globalAlpha = (.34 + near * .66) * v.con; g.lineWidth = 1 + near;
      g.beginPath(); g.moveTo(x + ux * gap, y + uy * gap); g.lineTo(x + ux * (gap + L), y + uy * (gap + L)); g.stroke();
    });
    this.stars.forEach((s, i) => {
      const [x, y] = pts[i], r = 1.3 + s.mag * 2.1;
      const near = v.sweep < 0 ? 0 : Math.max(0, 1 - Math.abs(v.sweep * this.far - this.rank[i] - 1) / 2.4);
      const bright = .13 + s.amount * .3 + s.lit * .57;
      this.spot(x, y, r * (4 + s.lit * 4 + s.pulse * 9 + near * 6), (s.lit * .75 + s.amount * .15 + s.pulse + near * .5) * v.con);
      g.globalAlpha = Math.min(1, bright) * v.con; g.fillStyle = '#f4f7ff';
      g.beginPath(); g.arc(x, y, r * (.7 + .3 * s.lit + s.pulse * .5), 0, 7); g.fill();
      if (s.amount > 0 && s.lit < 1) { g.globalAlpha = .75 * (1 - s.lit) * v.con; g.lineWidth = 1.2; g.beginPath(); g.arc(x, y, r + 5, -Math.PI / 2, -Math.PI / 2 + s.amount * Math.PI * 2); g.stroke(); }
      if (s.pulse > .01) { g.globalAlpha = s.pulse * .5 * v.con; g.lineWidth = 1; g.beginPath(); g.arc(x, y, r + 5 + (1 - s.pulse) * 20, 0, 7); g.stroke(); }
    });
  }

  weigh(sizes) { this.stars.forEach((s, i) => s.mag = sizes[i] ?? .4); this.draw(); }
  relight(ms = 500) { this.stars.forEach(s => { this.to(s, 'amount', 1, ms); this.to(s, 'lit', 1, ms); }); this.links.forEach(l => this.to(l, 'on', 1, ms)); }
  darken(ms = 500) { this.stars.forEach(s => { this.to(s, 'amount', 0, ms); this.to(s, 'lit', 0, ms); }); this.links.forEach(l => this.to(l, 'on', 0, ms, ease.inOut)); }
  progress(i, amount) { this.to(this.stars[i], 'amount', amount, 90, t => t); }
  verify(i) {
    const s = this.stars[i]; s.done = true;
    this.to(s, 'amount', 1, 80); this.to(s, 'lit', 1, 420);
    if (!this.reduced) { s.pulse = 1; this.to(s, 'pulse', 0, 900); }
    this.links.forEach(l => { if (l.l.includes(i) && l.l.every(n => this.stars[n].done)) this.to(l, 'on', 1, 620, ease.inOut, 120); });
  }
  place(where, ms = 900) {
    const p = where === 'stage' ? { cx: .5, cy: .4, size: .5, quiet: 0 } : { cx: .765, cy: .5, size: .56, quiet: 1 };
    return Promise.all(Object.entries(p).map(([k, x]) => this.to(this.v, k, x, ms, ease.inOut)));
  }
  // A single point of light opens into the sky, and later takes it all back in.
  async open() {
    if (this.reduced) { this.v.expand = 1; this.v.field = this.v.con = 0; this.to(this.v, 'field', 1, 220); return this.to(this.v, 'con', 1, 220); }
    await this.to(this.v, 'flare', 1, 380, ease.inOut);
    this.to(this.v, 'flare', 0, 620);
    return this.to(this.v, 'expand', 1, 1000);
  }
  async collapse() {
    if (this.reduced) { this.to(this.v, 'field', 0, 180); await this.to(this.v, 'con', 0, 180); this.v.expand = 0; return; }
    this.to(this.v, 'flare', 1, 460, ease.in, 80);
    await this.to(this.v, 'expand', 0, 540, ease.in);
    await this.to(this.v, 'flare', 0, 260);
  }
}
