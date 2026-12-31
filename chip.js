"use strict";
// The city drawn by the graphics chip, on a canvas of its own over the old one. Where the chip lacks something, chip() gives
// null and the page draws as before. The program says what stands where (chip.rs, city.rs); the pictures are in the .glsl files.
// As in chip.rs: how many numbers the head, a person and a vehicle have. Surfaces from LIFE on are alive.
const HEAD = 24, FIGURE = 72, RIDE = 20, SPARK = 10, GLYPH = 7, LIFE = 30000;
/// Finds how large a share of the dots this machine can keep up with. Called with the time since the last picture; calls set(share) on a change.
function pacer(set, shares = [1, .7, .45, .3]) {
  let at = 0, mean = 0, slow = 0, good = 0, first = 0, wait = 20000, done = false;
  const go = n => { at = n; mean = slow = good = 0; set(shares[n]); };
  return dt => {
    if (done || dt > 250) return;
    mean = mean ? mean * .95 + dt * .05 : dt;
    slow = mean > 21 ? slow + dt : 0; good = mean < 18 ? good + dt : 0;
    if (slow > 1500) {
      if (!at) first = mean;
      if (at < shares.length - 1) go(at + 1);
      // Fewer dots changed nothing: it is the screen that is slow, so all of them come back.
      else if (mean > first * .9) { done = true; go(0); }
    } else if (at && good > wait) { wait *= 2; go(at - 1); }
  };
}
async function chip(stage, city, letter, file) {
  const canvas = document.createElement("canvas");
  canvas.style.cssText = "position:absolute;inset:0;pointer-events:none";
  const gl = canvas.getContext("webgl2", { alpha: false, antialias: false, powerPreference: "high-performance" });
  if (!gl || !(gl.getExtension("EXT_color_buffer_half_float") || gl.getExtension("EXT_color_buffer_float"))) return null;
  const [scene, letters, life, air] = await Promise.all(["city.glsl", "letters.glsl", "life.glsl", "air.glsl"].map(async f => (await file(f)).text()));

  const flat = "#version 300 es\nin vec2 a;void main(){gl_Position=vec4(a,0.,1.);}";
  const program = (text, corners = flat) => {
    const p = gl.createProgram(), at = {};
    for (const [kind, t] of [[gl.VERTEX_SHADER, corners], [gl.FRAGMENT_SHADER, text]]) {
      const s = gl.createShader(kind); gl.shaderSource(s, t); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
      gl.attachShader(p, s);
    }
    gl.bindAttribLocation(p, 0, "a"); gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
    for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) {
      const n = gl.getActiveUniform(p, i).name.replace("[0]", ""); at[n] = gl.getUniformLocation(p, n);
    }
    return { p, at };
  };
  // The words of the screen, in the page's own letters, over everything.
  const WORDS = `#version 300 es
precision highp float; uniform sampler2D words, sheet; uniform vec2 cell; uniform float high; out vec4 o;
void main() { ivec2 at = ivec2(gl_FragCoord.x, high - gl_FragCoord.y), s = ivec2(cell), c = at / s, f = at - c * s;
  if (c.y >= textureSize(words, 0).y) discard;
  vec4 ink = texelFetch(words, ivec2(c.x * 2, c.y), 0), back = texelFetch(words, ivec2(c.x * 2 + 1, c.y), 0);
  if (back.a < .5) discard;
  int n = int(ink.a * 255. + .5);
  o = vec4(mix(back.rgb, ink.rgb, texelFetch(sheet, ivec2(n & 15, n >> 4) * s + f, 0).r), 1.); }`;
  const pick = (text, ...names) => text.replace("\n", "\n" + names.map(n => `#define ${n}\n`).join(""));
  const P = { scene: program(scene), sharp: program(letters), ride: program(life), person: program(pick(life, "PEOPLE")), spark: program(air, pick(air, "VERTEX")), glyph: program(pick(air, "LETTERS"), pick(air, "VERTEX", "LETTERS")), words: program(WORDS) };
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  // What flies comes as one list; each row of it is one little square.
  const flying = gl.createBuffer(), row = [[4, 3, 3], [4, 3, 0]].map((parts, k) => {
    const v = gl.createVertexArray(); gl.bindVertexArray(v); gl.bindBuffer(gl.ARRAY_BUFFER, flying);
    parts.reduce((at, n, i) => { if (n) { gl.enableVertexAttribArray(i + 1); gl.vertexAttribPointer(i + 1, n, gl.FLOAT, false, (k ? GLYPH : SPARK) * 4, at); gl.vertexAttribDivisor(i + 1, 1); } return at + n * 4; }, 0);
    // A light also knows where the next one is.
    if (!k) { gl.enableVertexAttribArray(4); gl.vertexAttribPointer(4, 3, gl.FLOAT, false, SPARK * 4, SPARK * 4); gl.vertexAttribDivisor(4, 1); }
    return v;
  });
  gl.bindVertexArray(null);
  const fly = (k, numbers, n) => { gl.bindVertexArray(row[k]); gl.bindBuffer(gl.ARRAY_BUFFER, flying); gl.bufferData(gl.ARRAY_BUFFER, numbers, gl.STREAM_DRAW);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, n); gl.bindVertexArray(null); };
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);

  const texture = (w, h, inside, form, type, from, soft) => {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    if (from instanceof HTMLCanvasElement) gl.texImage2D(gl.TEXTURE_2D, 0, inside, form, type, from);
    else gl.texImage2D(gl.TEXTURE_2D, 0, inside, w, h, 0, form, type, from);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, soft ? gl.LINEAR_MIPMAP_LINEAR : gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, soft ? gl.LINEAR : gl.NEAREST);
    for (const k of ["TEXTURE_WRAP_S", "TEXTURE_WRAP_T"]) gl.texParameteri(gl.TEXTURE_2D, gl[k], gl.CLAMP_TO_EDGE);
    if (soft && from) gl.generateMipmap(gl.TEXTURE_2D);
    return t;
  };
  // The place is asked for first and the memory named after: asking can make the memory move.
  const read = (Kind, place, n) => new Kind(city.memory.buffer, place, n);
  // The city itself never changes: its boxes as numbers, and the text on its walls. Copied at once, for the program's memory may move.
  const [at, long, first, many] = read(Uint32Array, city.city(), 4).slice();
  const head = JSON.parse(new TextDecoder().decode(read(Uint8Array, at, long)));
  const high = Math.ceil(many / 8192), all = new Float32Array(high * 8192);
  all.set(read(Float32Array, first, many));
  const D = texture(2048, high, gl.RGBA32F, gl.RGBA, gl.FLOAT, all);
  const lines = Math.ceil(head.text.length / 1024), code = Uint8Array.from({ length: lines * 1024 }, (_, i) => head.text.charCodeAt(i) || 0);
  const text = texture(1024, lines, gl.R8, gl.RED, gl.UNSIGNED_BYTE, code);
  const sheet = (w, h, soft) => {
    const c = document.createElement("canvas"); c.width = w * 16; c.height = h * 8;
    const g = c.getContext("2d", { willReadFrequently: true }); g.fillStyle = "#000"; g.fillRect(0, 0, c.width, c.height); g.fillStyle = "#fff";
    for (let n = 1; n < 127; n++) letter(g, n, n % 16 * w, (n >> 4) * h, w, h);
    return texture(0, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c, soft);
  };
  const signs = sheet(32, 64, true);
  // A wall seen along its length: letters keep their strokes.
  const slant = gl.getExtension("EXT_texture_filter_anisotropic");
  if (slant) { gl.bindTexture(gl.TEXTURE_2D, signs); gl.texParameteri(gl.TEXTURE_2D, slant.TEXTURE_MAX_ANISOTROPY_EXT, 8); }
  // Whether the letters lie on walls, roofs and roads, or stand on the glass as before.
  let lying = 2;

  let share = 1, made = [], frame, deep, A, B, C, W, H, cell, fine, word, wide, plain, cols, rows;
  function fit() {
    for (const t of made) gl.deleteTexture(t);
    if (frame) { gl.deleteFramebuffer(frame); gl.deleteRenderbuffer(deep); }
    const dpr = Math.min(devicePixelRatio || 1, 3), box = stage.getBoundingClientRect();
    canvas.width = Math.round(box.width * dpr); canvas.height = Math.round(box.height * dpr);
    // At most about two million dots are worked out; the letters over them stay as sharp as the screen.
    const s = Math.min(1, Math.sqrt(2.1e6 / (canvas.width * canvas.height))) * Math.sqrt(share);
    W = Math.round(canvas.width * s); H = Math.round(canvas.height * s);
    A = texture(W, H, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, null); B = texture(W, H, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, null, true);
    // Which surface, and where its letters begin: the bits of four numbers, because not every phone can draw into real ones.
    C = texture(W, H, gl.RGBA32UI, gl.RGBA_INTEGER, gl.UNSIGNED_INT, null);
    const r = Math.max(1, Math.round(dpr)); cell = [6 * r, 12 * r]; fine = sheet(...cell);
    const w = Math.max(5, Math.round(5.8 * dpr * Math.max(1, Math.sqrt(box.width * box.height / 5e5))));
    word = [w, w * 2]; wide = sheet(...word); cols = Math.ceil(canvas.width / w); rows = Math.floor(canvas.height / w / 2);
    plain = texture(cols * 2, rows, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, null);
    made = [A, B, C, fine, wide, plain];
    frame = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    [A, B, C].forEach((t, i) => gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.TEXTURE_2D, t, 0));
    // How far each dot is, so that nobody shines through a wall.
    deep = gl.createRenderbuffer(); gl.bindRenderbuffer(gl.RENDERBUFFER, deep); gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, W, H);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, deep);
    gl.drawBuffers([0, 1, 2].map(i => gl.COLOR_ATTACHMENT0 + i));
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) throw Error("no room for the picture");
  }
  const use = ({ p, at }, seen) => {
    gl.useProgram(p);
    Object.entries(seen).forEach(([n, t], i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, t); gl.uniform1i(at[n], i); });
    return at;
  };
  const aspect = () => canvas.height / canvas.width;
  /// Draws this moment. Bits as for words(): 2 the legend, 4 played with the fingers; and whether the city is green.
  function draw(bits, green) {
    const now = city.moment(aspect()), m = read(Float32Array, now, HEAD).slice(), [people, rides, sparks, glyphs] = m.subarray(16, 20);
    const air = people * FIGURE + rides * RIDE, live = read(Float32Array, now + HEAD * 4, air + sparks * SPARK + glyphs * GLYPH + m[21] * 4).slice();
    const one = i => i < people ? live.subarray(i * FIGURE, (i + 1) * FIGURE) : live.subarray(people * FIGURE + (i - people) * RIDE, people * FIGURE + (i - people + 1) * RIDE);
    // Who stands where, nearest first: their shadow and the light of their lamps lie on the ground.
    const all = Array.from({ length: people + rides }, (_, i) => { const s = one(i); return { i, s, far: Math.hypot(s[4] - m[0], s[5] - m[1]) }; }).sort((a, b) => a.far - b.far);
    const feet = new Float32Array(160);
    all.slice(0, 40).forEach(({ i, s }, n) => feet.set([s[4], s[5], s[6], i < people ? 0 : (s[8] > .5 ? 2 : 1) + (s[11] & 1 ? 10 : 0)], n * 4));
    const eye = u => { gl.uniform3f(u.eye, m[0], m[1], m[2]); gl.uniform3f(u.F, m[4], m[5], m[6]); gl.uniform3f(u.R, m[8], m[9], m[10]); gl.uniform3f(u.U, m[12], m[13], m[14]);
      gl.uniform2f(u.size, W, H); gl.uniform1f(u.aspect, aspect()); gl.uniform1f(u.time, m[3]);
      gl.uniform2f(u.full, canvas.width, canvas.height); gl.uniform2f(u.cell, ...cell); gl.uniform1f(u.deep, m[7]); gl.uniform1f(u.dark, m[11]); gl.uniform1f(u.hurt, m[15]); };
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame); gl.viewport(0, 0, W, H);
    let u = use(P.scene, { D, sheet: signs, letters: text }); eye(u);
    gl.uniform1f(u.letterMode, .6); gl.uniform1f(u.green, +green); gl.uniform1i(u.nFeet, Math.min(all.length, 40)); gl.uniform4fv(u.feet, feet);
    gl.uniform4f(u.world, head.ox, head.oy, head.hmax, head.repos); gl.uniform2f(u.grid, head.nx, head.ny);
    for (const [n, k] of [["bCell", "cells"], ["bItem", "items"], ["bPart", "parts"], ["bTree", "trees"], ["bCrate", "crates"], ["bStreet", "streets"], ["bRepo", "repo"]]) gl.uniform1i(u[n], head[k]);
    gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.ALWAYS); gl.drawArrays(gl.TRIANGLES, 0, 3);
    // People and vehicles, each only within its own part of the picture; the nearest first hides the most.
    gl.depthFunc(gl.LESS); gl.enable(gl.SCISSOR_TEST);
    let kind;
    for (const { i, s } of all) {
      const which = i < people ? P.person : P.ride;
      if (which !== kind) { u = use(kind = which, {}); eye(u); gl.uniform1f(u.green, +green); }
      const x = Math.floor(s[0] * W), y = Math.floor((1 - s[3]) * H);
      gl.scissor(x, y, Math.ceil(s[1] * W) - x, Math.ceil((1 - s[2]) * H) - y);
      gl.uniform1f(u.id, LIFE + i); gl.uniform4fv(u.f, s.subarray(4)); gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    gl.disable(gl.SCISSOR_TEST);
    if (sparks) { eye(use(P.spark, {})); const l = new Float32Array((sparks + 1) * SPARK).fill(1e6); l.set(live.subarray(air, air + sparks * SPARK)); fly(0, l, sparks); }
    gl.disable(gl.DEPTH_TEST);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, B); gl.generateMipmap(gl.TEXTURE_2D);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, canvas.width, canvas.height);
    u = use(P.sharp, { A, B, C, D, text, sheet: fine, big: signs }); eye(u);
    for (const [n, k] of [["bPart", "parts"], ["bCrate", "crates"], ["bTree", "trees"], ["bLeaf", "leaf"], ["bCode", "code"], ["bCell", "cells"], ["bItem", "items"], ["bName", "names"], ["bSign", "signs"]]) gl.uniform1i(u[n], head[k]);
    // Where walls lost their letters: place and seconds since.
    const holes = new Float32Array(32); holes.set(live.subarray(air + sparks * SPARK + glyphs * GLYPH)); gl.uniform4fv(u.hole, holes); gl.uniform1i(u.holes, m[21]);
    gl.uniform1f(u.lay, +lying); gl.uniform4f(u.world, head.ox, head.oy, head.hmax, head.repos); gl.uniform2f(u.grid, head.nx, head.ny);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (glyphs) {
      eye(use(P.glyph, { A, sheet: fine }));
      gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); fly(1, live.subarray(air + sparks * SPARK), glyphs); gl.disable(gl.BLEND);
    }

    const bytes = read(Uint8Array, city.words(cols, rows, aspect(), bits), cols * rows * 8);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, plain);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, cols * 2, rows, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    u = use(P.words, { words: plain, sheet: wide }); gl.uniform2f(u.cell, ...word); gl.uniform1f(u.high, canvas.height);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  fit(); draw(0, true);
  const wrong = gl.getError(); if (wrong) throw Error("the graphics chip says " + wrong);
  stage.append(canvas);
  return { lay: on => lying = +(on ?? (lying + 2) % 3), fit, draw, aspect, canvas, gl, pace: pacer(s => { share = s; fit(); }) };
}
