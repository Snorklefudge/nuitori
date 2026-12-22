// Realistyczny podgląd haftu (WebGL2). Każdy ścieg to nić z wysokością: wchodzi w materiał przy wkłuciach, unosi się
// w środku i leży na tym, co uszyto pod nią. Kolejność i rowki między nićmi wychodzą z bufora głębi, cienie z mapy wysokości.
// Przebiegi: ściegi (kolor + wysokość, z nadpróbkowaniem) → cienie i zagłębienia → zmniejszenie do rozmiaru ekranu.

type Block = { rgb: number[]; runs: number[][]; objs?: number[] };

const W = 0.4; // szerokość nici na wzorze (mm): 40 wt, spłaszczona
const T = 0.2; // jej grubość (mm)
const CELL = 0.2; // siatka wysokości: ile nici już leży w danym miejscu (mm)
const PACK = 0.6; // nici się ugniatają: warstwa podnosi następną tylko o część grubości
const LIFT = 0.12; // przewaga późniejszego obiektu w buforze głębi (mm), nie wpływa na cienie
const FLOATS = 12;

/// Ściegi gotowe do rysowania. `ends[i]` = które z kolei wkłucie kończy ścieg i (symulator).
type Mesh = { data: Float32Array; n: number; ends: Uint32Array; segs: { obj: number; start: number; n: number }[]; zmax: number; box: [number, number, number, number] };

function build(blocks: Block[], hidden: number[], pull: number): Mesh {
  let cap = 0, x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const b of blocks) for (const r of b.runs) {
    cap += r.length / 2;
    for (let i = 0; i < r.length; i += 2) {
      x0 = Math.min(x0, r[i]); x1 = Math.max(x1, r[i]);
      y0 = Math.min(y0, r[i + 1]); y1 = Math.max(y1, r[i + 1]);
    }
  }
  const data = new Float32Array(cap * FLOATS), ends = new Uint32Array(cap), segs: Mesh["segs"] = [];
  if (!cap) return { data, n: 0, ends, segs, zmax: 1, box: [0, 0, 0, 0] };
  const gw = Math.ceil((x1 - x0) / CELL) + 3, gh = Math.ceil((y1 - y0) / CELL) + 3;
  const grid = new Float32Array(gw * gh);
  let n = 0, pts = 0, zmax = 0, order = 0, last: unknown;
  for (const b of blocks) {
    const [R, G, B] = b.rgb.map((v) => (v / 255) ** 2.2);
    b.runs.forEach((r, ri) => {
      const obj = b.objs?.[ri] ?? -1;
      const first = pts;
      pts += r.length / 2;
      if (hidden.includes(obj)) return;
      // Późniejszy obiekt leży na wierzchu całego wcześniejszego, także na jego zgrubieniach przy brzegu.
      const key = b.objs ? obj : b;
      if (key !== last) (last = key), order++;
      let seg = segs.at(-1);
      if (seg?.obj !== obj) segs.push((seg = { obj, start: n, n: 0 }));
      for (let i = 2; i < r.length; i += 2) {
        let ax = r[i - 2], ay = r[i - 1], bx = r[i], by = r[i + 1];
        const dx = bx - ax, dy = by - ay, l = Math.hypot(dx, dy);
        if (l < 0.02) continue;
        // Ściąganie: nić zawracająca na brzegu wciąga materiał, więc uszyty kształt jest węższy niż w pliku (plik ma na to kompensację).
        const s = Math.min(pull * Math.min(1, l / 2.5), l * 0.25) / l;
        if (i > 2 && (ax - r[i - 4]) * dx + (ay - r[i - 3]) * dy < 0) (ax += dx * s), (ay += dy * s);
        if (i + 3 < r.length && (r[i + 2] - r[i]) * dx + (r[i + 3] - r[i + 1]) * dy < 0) (bx -= dx * s), (by -= dy * s);
        // Wysokość pod ściegiem (osobno na obu połowach), potem dołożenie jego własnej grubości.
        const len = Math.hypot(bx - ax, by - ay), m = Math.max(2, Math.ceil(len / CELL));
        const nx = -dy / l, ny = dx / l, add = (T * W * (len / m) * PACK) / (CELL * CELL);
        const z = [0, 0]; // naprężona nić opiera się na najwyższym miejscu pod sobą
        for (const put of [false, true]) for (let j = 0; j < m; j++) {
          const f = (j + 0.5) / m, x = ax + (bx - ax) * f - x0, y = ay + (by - ay) * f - y0;
          let under = 0;
          for (let k = -1; k <= 1; k++) {
            const c = (((y + ny * k * CELL) / CELL + 1) | 0) * gw + (((x + nx * k * CELL) / CELL + 1) | 0);
            const w = k ? 0.25 : 0.5;
            if (put) grid[c] += add * w;
            else under += grid[c] * w;
          }
          if (put || (len > 1 && Math.min(f, 1 - f) * len < 0.35)) continue; // przy wkłuciach nić schodzi w materiał
          if (f < 0.6) z[0] = Math.max(z[0], under);
          if (f > 0.4) z[1] = Math.max(z[1], under);
        }
        data.set([ax, ay, bx, by, z[0], z[1], (Math.sin(n * 12.9898) * 43758.5453) % 1, order * LIFT, R, G, B, 0], n * FLOATS);
        zmax = Math.max(zmax, z[0], z[1]);
        ends[n++] = first + i / 2 + 1;
        seg!.n++;
      }
    });
  }
  return { data, n, ends, segs, zmax: zmax + order * LIFT + 2 * T, box: [x0, y0, x1, y1] };
}

const HEAD = `#version 300 es
precision highp float;
const float W = ${W.toFixed(3)}, T = ${T.toFixed(3)}, CAP = 0.09;
const vec3 LIGHT = normalize(vec3(-0.38, -0.5, 1.0));
`;
const STITCH_VS = HEAD + `
layout(location=0) in vec4 ab; layout(location=1) in vec4 zz; layout(location=2) in vec4 col;
uniform vec4 view; uniform float px;
out vec2 p; flat out float L; flat out vec2 dir; flat out vec4 vz; flat out vec3 vc;
void main() {
  vec2 c = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1) * 2.0 - 1.0), d = ab.zw - ab.xy;
  L = length(d); dir = d / max(L, 1e-4); vz = zz; vc = col.rgb;
  p = vec2(mix(-CAP - px, L + CAP + px, c.x), c.y * (W * 0.55 + px));
  gl_Position = vec4((ab.xy + dir * p.x + vec2(-dir.y, dir.x) * p.y) * view.xy + view.zw, 0.0, 1.0);
}`;
const STITCH_FS = HEAD + `
in vec2 p; flat in float L; flat in vec2 dir; flat in vec4 vz; flat in vec3 vc;
uniform float px, zmax;
layout(location=0) out vec4 color; layout(location=1) out vec2 height;
void main() {
  float s = p.x, e = min(s, L - s), sgn = s < L * 0.5 ? 1.0 : -1.0;
  // Łuk nici: przy wkłuciu schodzi w materiał, dalej leży płasko; długi ścieg (satyna) unosi się w środku.
  float rise = min(0.75, L * 0.45) + CAP, u = clamp((e + CAP) / rise, 0.0, 1.0), arc = 1.0 - (1.0 - u) * (1.0 - u);
  float low = smoothstep(0.1, 0.9, L); // krótkie ściegi (rygle, zakręty) toną między dłuższymi
  if (e < -CAP) discard;
  float m = 2.0 * s / max(L, 1e-3) - 1.0, loft = 0.5 * min(L / 4.0, 1.0);
  float hw = 0.5 * W * mix(0.5, 1.0, arc) * mix(0.75, 1.0, low) * (1.0 + 0.06 * vz.z), t = p.y / hw;
  if (abs(t) > 1.0) discard;
  float round_ = sqrt(1.0 - t * t);
  // Skręt dwóch splotów: ukośne rowki, znikają, gdy są drobniejsze niż piksel.
  float detail = 1.0 - smoothstep(0.05, 0.22, px);
  float tw = 6.2832 * (s / 0.62 + vz.z) - 2.2 * asin(t), ridge = sqrt(0.5 + 0.5 * cos(tw));
  float fine = 1.0 - smoothstep(0.004, 0.02, px);
  float fibre = 0.5 + 0.5 * sin(tw * 9.0 + 2.0 * sin(s * 7.0 + vz.z * 40.0));
  float h = (0.15 + 0.85 * arc) * mix(0.35, 1.0, low) * (1.0 + loft * (1.0 - m * m)) * round_ * (1.0 - 0.16 * detail * (1.0 - ridge));
  float z = mix(vz.x, vz.y, smoothstep(0.2, 0.8, s / max(L, 1e-3))) + T * h;
  float slope = sgn * T * 1.4 * (1.0 - u) / rise - T * loft * 4.0 * m / max(L, 0.5);
  vec3 side = vec3(-dir.y, dir.x, 0.0), along = vec3(dir, 0.0);
  float tilt = 0.35 * detail * sin(tw) * 0.5;
  vec3 N = normalize(side * (t * 0.9 + tilt) - along * (slope + tilt * 0.6) + vec3(0.0, 0.0, round_ + 0.25));
  vec3 H = normalize(LIGHT + vec3(0.0, 0.0, 1.0));
  // Światło rozproszone + połysk wzdłuż nici (poliester trilobal): pasmo tam, gdzie nić leży prostopadle do światła.
  float dif = 0.5 + 0.5 * dot(N, LIGHT), th = dot(normalize(along + vec3(0.0, 0.0, slope)), H);
  float sheen = pow(max(0.0, 1.0 - th * th), 30.0) * pow(max(0.0, dot(N, H)), 14.0) * mix(1.0, 0.4 + 0.9 * ridge * fibre, fine);
  float shade = mix(0.2, 1.0, arc) * mix(0.45, 1.0, round_) * mix(1.0, 0.5 + 0.5 * ridge, detail) * mix(1.0, 0.78 + 0.22 * fibre, fine);
  // W cieniu światło odbija się od sąsiednich nici tego samego koloru: ciemniej, ale i bardziej nasyconym kolorem.
  vec3 deep = pow(vc, vec3(1.0 + 0.35 * (1.0 - shade)));
  vec3 c = deep * (1.0 + 0.08 * vz.z) * dif * dif * 1.62 * shade + (0.12 + 0.88 * vc) * sheen * 0.42 * shade;
  color = vec4(c, 1.0);
  height = vec2(z, 1.0);
  gl_FragDepth = 1.0 - (z + vz.w) / zmax;
}`;
const FULL_VS = HEAD + `
uniform vec2 used; uniform float flip; out vec2 uv;
void main() {
  vec2 c = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  uv = vec2(c.x, mix(c.y, 1.0 - c.y, flip)) * used;
  gl_Position = vec4(c * 2.0 - 1.0, 0.0, 1.0);
}`;
const SHADE_FS = HEAD + `
in vec2 uv; uniform sampler2D colorT, heightT; uniform vec2 mm; uniform float ppm;
out vec4 o;
void main() {
  vec2 hz = texture(heightT, uv).rg;
  float occ = 0.0, near = 0.0;
  // Dwa promienie: styk nici (0,18 mm) i cień kształtu leżącego wyżej (0,55 mm), przesunięty od światła.
  for (int i = 0; i < 16; i++) {
    float a = float(i) * 2.39996, big = float(i & 1), r = mix(0.18, 0.55, big) * sqrt((float(i) + 1.0) / 16.0);
    vec2 q = uv + (vec2(cos(a), sin(a)) * r + LIGHT.xy * mix(0.05, 0.38, big)) * mm;
    vec2 s = textureLod(heightT, q, max(0.0, log2(ppm * r * 0.5))).rg;
    float d = clamp((s.r - hz.r * max(hz.g, 0.0) - 0.02) / 0.22, 0.0, 1.0);
    occ += d / 16.0;
    near += s.g / 16.0;
  }
  if (hz.g > 0.5) o = vec4(texture(colorT, uv).rgb * (1.0 - 0.8 * occ), 1.0);
  else o = vec4(0.0, 0.0, 0.0, clamp(occ * 0.75 + near * 0.12, 0.0, 0.6));
}`;
const DOWN_FS = HEAD + `
in vec2 uv; uniform sampler2D colorT; uniform float lod; out vec4 o;
void main() {
  vec4 c = textureLod(colorT, uv, lod);
  vec3 l = c.rgb / max(c.a, 1e-4);
  o = vec4(mix(l * 12.92, 1.055 * pow(l, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, l)) * c.a, c.a);
}`;

type GL = WebGL2RenderingContext;
type Prog = { p: WebGLProgram; u: (name: string) => WebGLUniformLocation | null };
type State = {
  gl: GL; canvas: HTMLCanvasElement; stitch: Prog; shade: Prog; down: Prog; vao: WebGLVertexArrayObject; buf: WebGLBuffer;
  fbo: WebGLFramebuffer; out: WebGLFramebuffer; tex: WebGLTexture[]; depth: WebGLRenderbuffer; tw: number; th: number; mesh: Mesh | null;
};
let st: State | null | undefined; // null = brak WebGL2 (rysowane są zwykłe ściegi)

function init(): State | null {
  const canvas = document.createElement("canvas");
  const gl = canvas.getContext("webgl2", { antialias: false, alpha: true, premultipliedAlpha: true, powerPreference: "high-performance" });
  if (!gl || !gl.getExtension("EXT_color_buffer_float")) return null;
  canvas.addEventListener("webglcontextlost", () => (st = undefined)); // sterownik zresetowany: następne rysowanie zaczyna od nowa
  const prog = (vs: string, fs: string): Prog => {
    const p = gl.createProgram()!;
    for (const [type, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error("shader: " + gl.getAttachedShaders(p)!.map((s) => gl.getShaderInfoLog(s)).join());
    const cache = new Map<string, WebGLUniformLocation | null>();
    return { p, u: (n) => (cache.has(n) || cache.set(n, gl.getUniformLocation(p, n)), cache.get(n)!) };
  };
  try {
    const vao = gl.createVertexArray()!, buf = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    for (let i = 0; i < 3; i++) {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, 4, gl.FLOAT, false, FLOATS * 4, i * 16);
      gl.vertexAttribDivisor(i, 1);
    }
    return { gl, canvas, stitch: prog(STITCH_VS, STITCH_FS), shade: prog(FULL_VS, SHADE_FS), down: prog(FULL_VS, DOWN_FS), vao, buf,
      fbo: gl.createFramebuffer()!, out: gl.createFramebuffer()!, tex: [], depth: gl.createRenderbuffer()!, tw: 0, th: 0, mesh: null };
  } catch (e) {
    console.error(e);
    return null;
  }
}

/// Tekstury robocze (tw × th px): kolor, wysokość, wynik z cieniami. Rosną, nie maleją.
function targets(s: State, w: number, h: number) {
  if (w <= s.tw && h <= s.th) return;
  const { gl } = s;
  (s.tw = Math.max(w, s.tw)), (s.th = Math.max(h, s.th));
  s.tex.forEach((t) => gl.deleteTexture(t));
  s.tex = [gl.SRGB8_ALPHA8, gl.RG16F, gl.SRGB8_ALPHA8].map((f) => {
    const t = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texStorage2D(gl.TEXTURE_2D, 6, f, s.tw, s.th);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return t;
  });
  gl.bindRenderbuffer(gl.RENDERBUFFER, s.depth);
  gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, s.tw, s.th);
  gl.bindFramebuffer(gl.FRAMEBUFFER, s.fbo);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, s.tex[0], 0);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT1, gl.TEXTURE_2D, s.tex[1], 0);
  gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, s.depth);
  gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]);
  gl.bindFramebuffer(gl.FRAMEBUFFER, s.out);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, s.tex[2], 0);
}

/// Realistyczny obrazek całego wzoru (PNG w base64) z marginesem 5 mm. `fabric` = kolor tła, null = przezroczyste.
/// null = brak WebGL2 (wtedy rysuje silnik po staremu).
export function realisticPng(blocks: Block[], fabric: string | null, pull: number): string | null {
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const b of blocks) for (const r of b.runs) for (let i = 0; i < r.length; i += 2) {
    (x0 = Math.min(x0, r[i])), (x1 = Math.max(x1, r[i]));
    (y0 = Math.min(y0, r[i + 1])), (y1 = Math.max(y1, r[i + 1]));
  }
  if (x0 > x1) return null;
  const M = 5, w = x1 - x0 + 2 * M, h = y1 - y0 + 2 * M;
  const k = Math.min(20, 4000 / Math.max(w, h)); // 20 px/mm ≈ 500 dpi, najwyżej 4000 px
  const c = document.createElement("canvas");
  (c.width = Math.round(w * k)), (c.height = Math.round(h * k));
  const ctx = c.getContext("2d")!;
  if (fabric) (ctx.fillStyle = fabric), ctx.fillRect(0, 0, c.width, c.height);
  if (!paintRealistic(ctx, blocks, k, (M - x0) * k, (M - y0) * k, { pull })) return null;
  return c.toDataURL("image/png").split(",")[1];
}

let meshKey: { blocks: Block[]; hidden: string; pull: number } | null = null;

/// Rysuje ściegi na ctx (piksele urządzenia). k = px urządzenia na mm, (ox, oy) = położenie (0, 0) mm w px urządzenia.
/// `pull` = ściąganie materiału (mm na stronę), `sim` = ile wkłuć już uszyto (null = wszystko).
/// false = brak WebGL2, nic nie narysowano.
export function paintRealistic(
  ctx: CanvasRenderingContext2D, blocks: Block[], k: number, ox: number, oy: number,
  { hidden = [], alpha = () => 1, pull = 0.15, sim = null }: { hidden?: number[]; alpha?: (obj: number) => number; pull?: number; sim?: number | null } = {},
): boolean {
  if (st === undefined) (st = init()), (meshKey = null);
  if (!st) return false;
  const s = st, { gl } = s, hk = hidden.join();
  if (!meshKey || meshKey.blocks !== blocks || meshKey.hidden !== hk || meshKey.pull !== pull) {
    s.mesh = build(blocks, hidden, pull);
    meshKey = { blocks, hidden: hk, pull };
    gl.bindBuffer(gl.ARRAY_BUFFER, s.buf);
    gl.bufferData(gl.ARRAY_BUFFER, s.mesh.data.subarray(0, s.mesh.n * FLOATS), gl.STATIC_DRAW);
  }
  const mesh = s.mesh!;
  let count = mesh.n;
  if (sim != null) {
    let lo = 0;
    while (lo < count) {
      const mid = (lo + count) >> 1;
      if (mesh.ends[mid] <= sim) lo = mid + 1;
      else count = mid;
    }
  }
  // Widoczny wycinek wzoru (px urządzenia).
  const [bx0, by0, bx1, by1] = mesh.box, M = 1.2;
  const x0 = Math.max(0, Math.floor(ox + k * (bx0 - M))), y0 = Math.max(0, Math.floor(oy + k * (by0 - M)));
  const w = Math.min(ctx.canvas.width, Math.ceil(ox + k * (bx1 + M))) - x0, h = Math.min(ctx.canvas.height, Math.ceil(oy + k * (by1 + M))) - y0;
  if (!count || w <= 0 || h <= 0) return true;
  // Nadpróbkowanie: nić ma mieć co najmniej ~6 px, zawsze ≥ 2×; ograniczone pamięcią karty.
  const up = (v: number) => Math.ceil(v / 128) * 128;
  let ss = 2;
  while (ss < 8 && k * ss < 14) ss *= 2;
  while (ss > 1 && (up(w) * up(h) * ss * ss > 20e6 || Math.max(up(w), up(h)) * ss > gl.getParameter(gl.MAX_TEXTURE_SIZE))) ss /= 2;
  targets(s, up(w) * ss, up(h) * ss);
  if (s.canvas.width < w || s.canvas.height < h) (s.canvas.width = Math.max(s.canvas.width, up(w))), (s.canvas.height = Math.max(s.canvas.height, up(h)));
  const vw = w * ss, vh = h * ss, used = [vw / s.tw, vh / s.th], ppm = k * ss;
  const bind = (i: number, unit: number) => (gl.activeTexture(gl.TEXTURE0 + unit), gl.bindTexture(gl.TEXTURE_2D, s.tex[i]));

  const pass = (start: number, n: number, a: number) => {
    gl.bindVertexArray(s.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, s.buf);
    for (let i = 0; i < 3; i++) gl.vertexAttribPointer(i, 4, gl.FLOAT, false, FLOATS * 4, i * 16 + start * FLOATS * 4);
    gl.bindFramebuffer(gl.FRAMEBUFFER, s.fbo);
    gl.viewport(0, 0, vw, vh);
    gl.enable(gl.DEPTH_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(s.stitch.p);
    gl.uniform4f(s.stitch.u("view"), (2 * k) / w, (2 * k) / h, (2 * (ox - x0)) / w - 1, (2 * (oy - y0)) / h - 1);
    gl.uniform1f(s.stitch.u("px"), 1 / ppm);
    gl.uniform1f(s.stitch.u("zmax"), mesh.zmax);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, n);
    gl.disable(gl.DEPTH_TEST);

    bind(1, 1);
    gl.generateMipmap(gl.TEXTURE_2D);
    bind(0, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, s.out);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(s.shade.p);
    gl.uniform1i(s.shade.u("colorT"), 0);
    gl.uniform1i(s.shade.u("heightT"), 1);
    gl.uniform2f(s.shade.u("used"), used[0], used[1]);
    gl.uniform1f(s.shade.u("flip"), 0);
    gl.uniform2f(s.shade.u("mm"), ppm / s.tw, ppm / s.th);
    gl.uniform1f(s.shade.u("ppm"), ppm);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    bind(2, 0);
    if (ss > 1) gl.generateMipmap(gl.TEXTURE_2D);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, s.canvas.height - h, w, h);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(s.down.p);
    gl.uniform1i(s.down.u("colorT"), 0);
    gl.uniform2f(s.down.u("used"), used[0], used[1]);
    gl.uniform1f(s.down.u("flip"), 1);
    gl.uniform1f(s.down.u("lod"), Math.log2(ss));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = a;
    ctx.drawImage(s.canvas, 0, 0, w, h, x0, y0, w, h);
    ctx.restore();
  };
  // Obiekty o tym samym kryciu razem (zwykle wszystkie); półprzezroczysty obiekt nakładany osobno, jako całość.
  for (let i = 0; i < mesh.segs.length; ) {
    const { start } = mesh.segs[i], a = alpha(mesh.segs[i].obj);
    let n = 0;
    do n += mesh.segs[i++].n; while (i < mesh.segs.length && a === 1 && alpha(mesh.segs[i].obj) === 1);
    n = Math.min(n, count - start);
    if (n > 0) pass(start, n, a);
  }
  return true;
}
