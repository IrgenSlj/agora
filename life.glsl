#version 300 es
// People and vehicles, one at a time: a ray walks toward the shape, which is given by its distance. The same shapes as in src/figure.rs and src/vehicle.rs.
precision highp float;
precision highp int;
uniform vec2 size;
uniform float aspect, time, green, id;
uniform vec3 eye, F, R, U;
uniform vec4 f[17];
layout(location = 0) out vec4 oCol;
layout(location = 1) out vec4 oGlow;
layout(location = 2) out uvec4 oId;

float sm(float x) { float t = clamp(x, 0., 1.); return t * t * (3. - 2. * t); }
vec3 hsl(float h, float s, float l) { vec3 k = mod(vec3(0., 8., 4.) + h / 30., 12.); return l - s * min(l, 1. - l) * clamp(min(k - 3., 9. - k), -1., 1.); }
float capsule(vec3 p, vec3 a, vec3 b, float r) { vec3 ab = b - a, ap = p - a; return length(ap - ab * clamp(dot(ap, ab) / dot(ab, ab), 0., 1.)) - r; }
float most(vec3 v) { return max(v.x, max(v.y, v.z)); }
float box(vec3 p, vec3 c, vec3 s, float r) { vec3 q = abs(p - c) - s; return length(max(q, 0.)) + min(most(q), 0.) - r; }
float join(float a, float b, float k) { float h = clamp(.5 + .5 * (b - a) / k, 0., 1.); return mix(b, a, h) - k * h * (1. - h); }
vec2 spin(vec2 v, float a) { float s = sin(a), c = cos(a); return vec2(v.x * c - v.y * s, v.x * s + v.y * c); }
float luma(vec3 c) { return dot(c, vec3(.34, .50, .16)); }

#ifdef PEOPLE
// ---- People. Lengths are in the figure's own units: a head ends at 1.3. It faces -y.
#define SIZE f[0].w
#define KIND f[1].y
#define BROAD f[1].z
#define AIM f[1].w
#define LEAN f[2]
#define HANDS f[3].xy
#define HEM f[3].zw
#define TURNED f[6].w
#define HELD f[7].w
#define WEARS f[8].x
#define HAT f[8].y
#define CARRIES f[8].z
const vec3 BAG = vec3(.31, .03, .52), CASE = vec3(.265, 0., .47), SHADE = vec3(.10, -.06, 1.40), DISC = vec3(.20, -.16, 1.36);
bool bit(int b) { return (int(f[8].w) >> b & 1) == 1; }
/// A point as the upper body has it when it stands straight.
vec3 upper(vec3 p) { float h = max(p.z - .62, 0.); return vec3(p.x - LEAN.x - LEAN.z * h, p.y - LEAN.w * h, p.z - LEAN.y); }
vec3 inHead(vec3 p) { return vec3(spin(p.xy, f[1].x), p.z); }
float glasses(vec3 h) { return min(box(vec3(abs(h.x), h.yz), vec3(.036, -.088, 1.186), vec3(.022, .006, .013), .009), box(h, vec3(0., -.088, 1.194), vec3(.05, .004, .003), .005)); }
vec3 hand(float side, float back) { return vec3(.05 * side, back - .02, -.35 + .35 * max(-back, 0.)); }
float arm(float d, vec3 p, vec3 from, float side, float back) {
  vec3 e = from + vec3(.035 * side, .45 * back + .02, -.18), h = from + hand(side, back);
  return join(join(d, capsule(p, from, e, .043), .03), capsule(p, e, h, .036), .02);
}
float legs(float d, vec3 p, float r) {
  for (int i = 0; i < 2; i++) {
    vec3 hip = vec3((i == 0 ? -.07 : .07) + LEAN.x, 0., .62 + LEAN.y), knee = f[4 + i].xyz, foot = f[6 + i].xyz;
    d = join(d, capsule(p, hip, knee, r), .03);
    d = min(d, capsule(p, knee, foot, r * .86));
    vec3 q = p - foot + vec3(0., 0., .03);
    d = min(d, box(vec3(spin(q.xy, f[4 + i].w), q.z), vec3(0., -.03, 0.), vec3(.026, .065, .013), .016));
  }
  return d;
}
float person(vec3 p) {
  vec3 ground = vec3(p.x / BROAD, p.yz);
  p = upper(p);
  vec3 own = p, h = inHead(own);
  p = vec3(p.x / BROAD, p.y / max(BROAD, .95), p.z);
  float d = length(vec3(h.x * 1.08, h.y, (h.z - 1.19) * .9)) - .10, slim = f[9].z, hem = f[9].x;
  if (bit(0)) d = join(d, capsule(h, vec3(0., .045, 1.19), vec3(0., .075, 1.03), .075), .03);
  if (HAT == 1.) d = min(min(d, box(h, vec3(0., -.035, 1.262), vec3(.062, .095, .006), .012)), length(vec3(h.xy, (h.z - 1.255) * 1.3)) - .098);
  else if (HAT == 2.) d = min(min(d, max(length(h.xy) - .15, abs(h.z - 1.262) - .010)), capsule(h, vec3(0., 0., 1.27), vec3(0., 0., 1.315), .082));
  else if (HAT == 3.) d = min(d, length(h - vec3(0., .055, 1.315)) - .052);
  if (WEARS == 3.) d = join(d, capsule(p, vec3(-.05, .085, 1.02), vec3(.05, .085, 1.02), .062), .04);
  if (bit(1)) d = min(d, glasses(h));
  d = min(d, capsule(p, vec3(0., 0., .98), vec3(0., 0., 1.1), .045));
  d = min(d, length(vec3(p.xy, (p.z - 1.045) * 1.7)) - .078);
  d = join(d, capsule(p, vec3(slim - .145, 0., .965), vec3(.145 - slim, 0., .965), .058), .04);
  d = join(d, capsule(p, vec3(0., .01, .68), vec3(0., 0., .92), .122 - slim), .06);
  float k = clamp((.74 - p.z) / (.74 - hem), 0., 1.);
  vec2 s = p.xy - HEM * k;
  float skirt = (length(vec2(s.x, s.y * 1.25)) - (.118 + f[9].y * k)) * .8;
  d = join(d, max(max(skirt, p.z - .74), hem - p.z), .04);
  d = legs(d, ground, WEARS == 2. ? .040 : .056);
  float sh = .18 - slim;
  d = arm(d, p, vec3(-sh, 0., .95), -1., HANDS.x);
  vec3 up = CARRIES == 2. ? vec3(.10, -.20, .87) : CARRIES == 4. ? vec3(.11, -.13, .86) : CARRIES == 6. ? vec3(.20, -.17, .88) : CARRIES == 7. ? vec3(.17, -.12, .92) : vec3(0);
  if (up.x > 0.) {
    d = join(d, capsule(p, vec3(sh, 0., .95), vec3(.22, -.03, .76), .042), .03);
    d = join(d, capsule(p, vec3(.22, -.03, .76), up, .036), .03);
  } else d = arm(d, p, vec3(sh, 0., .95), 1., HANDS.y * (CARRIES == 5. ? .2 : 1.));
  d *= min(BROAD, 1.);
  vec3 q = own;
  if (CARRIES == 1.) d = min(min(d, box(q, BAG, vec3(.02, .075, .06), .015)), capsule(q, vec3(-.12, -.02, 1.), vec3(.29, .02, .6), .014));
  else if (CARRIES == 2.) d = min(d, box(q, vec3(.07, -.235, .91), vec3(.028, .004, .045), .008));
  else if (CARRIES == 3.) d = min(d, box(q, vec3(0., .17, .82), vec3(.085, .035, .12), .035));
  else if (CARRIES == 4.) { vec3 r = q - SHADE + vec3(0., 0., .30); d = min(min(d, max(abs(length(r) - .40) - .012, .16 - r.z) * .9), capsule(q, vec3(.11, -.13, .80), SHADE + vec3(0., 0., .12), .012)); }
  else if (CARRIES == 5.) d = min(d, box(q, CASE, vec3(.018, .10, .065), .012));
  else if (CARRIES == 6.) { vec3 r = q - DISC; d = min(min(d, max(length(r.xz) - .10, abs(r.y) - .010)), capsule(q, vec3(.20, -.17, .80), DISC, .012)); }
  else if (CARRIES == 7.) d = min(min(d, capsule(q, vec3(.17, -.20, .84), vec3(.13, .22, 1.16), .014)), box(q, vec3(.125, .23, 1.17), vec3(.075, .018, .02), .012));
  return d;
}
/// An agent in a long coat or a suit.
float dark(vec3 p) {
  bool wide = KIND == 1.;
  vec3 ground = p; p = upper(p);
  vec3 h = inHead(p);
  float d = min(length(vec3(h.x * 1.10, h.y, (h.z - 1.19) * .88)) - .098, glasses(h));
  d = min(d, capsule(p, vec3(0., 0., .98), vec3(0., 0., 1.1), .045));
  d = join(d, capsule(p, vec3(-.165, 0., .965), vec3(.165, 0., .965), .060), .04);
  d = join(d, capsule(p, vec3(0., .01, .68), vec3(0., 0., .93), .122), .06);
  if (wide) d = min(d, max(max(abs(length(p.xy) - .088) - .010, abs(p.z - 1.045) - .055), -.02 - p.y - abs(p.x)) * .8);
  float hem = wide ? .10 : .56, k = clamp((.74 - p.z) / (.74 - hem), 0., 1.);
  vec2 s = p.xy - HEM * vec2(1.3, 1.4) * k;
  float skirt = (length(vec2(s.x, s.y * 1.25)) - (.120 + (wide ? .145 : .018) * k)) * .8;
  d = join(d, max(max(skirt, p.z - .74), hem - p.z), .05);
  if (wide) d = max(d, -max(max(abs(s.x) - .05 * k, s.y), p.z - .62));
  d = legs(d, ground, .053);
  float up = sm(AIM * 3.);
  for (int i = 0; i < 2; i++) {
    float side = i == 1 ? 1. : -1., sway = .8 * f[3][i];
    bool armed = i == 1 || wide;
    vec3 q = vec3(p.x * side, p.yz), e = vec3(.225, .01 + sway * .5, .77), w = vec3(.235, -.05 + sway, .60);
    if (armed) { e = mix(e, vec3(.19, -.15, .93), up); w = mix(w, vec3(.13, -.32, .965), up); }
    d = join(d, capsule(q, vec3(.19, 0., .95), e, .045), .03);
    d = join(d, capsule(q, e, w, .038), .02);
    if (armed) d = min(d, capsule(q, w + vec3(0., 0., .03 * up), w + vec3(0., -.03 - .10 * up, -.09 * (1. - up) + .03 * up), .017));
  }
  return d;
}
/// An agent with hood, coat and rifle.
float hooded(vec3 p) {
  vec3 ground = p; p = upper(p);
  vec3 h = inHead(p);
  float d = max(length(vec3(h.xy, (h.z - 1.17) * .86)) - .102, .068 - length(h - vec3(0., -.1, 1.15)));
  d = join(d, capsule(p, vec3(-.17, 0., .98), vec3(.17, 0., .98), .066), .07);
  d = join(d, capsule(p, vec3(0., .01, .70), vec3(0., 0., .94), .128), .08);
  float k = clamp((.74 - p.z) / .5, 0., 1.);
  vec2 s = p.xy - HEM * k;
  float coat = (length(vec2(s.x * (1. - .12 * k), s.y * 1.25)) - (.118 + .12 * k)) * .8;
  d = join(d, max(max(coat, p.z - .74), .27 - p.z), .06);
  d = max(d, -max(max(abs(s.x) - .028 * k, s.y), p.z - .6));
  d = legs(d, ground, .050);
  d = join(d, capsule(p, vec3(-.2, 0., .95), vec3(-.23, -.10, .76), .048), .03);
  d = join(d, capsule(p, vec3(-.23, -.10, .76), vec3(-.03, -.25, .82), .040), .03);
  d = join(d, capsule(p, vec3(.2, 0., .95), vec3(.25, -.06, .74), .048), .03);
  d = join(d, capsule(p, vec3(.25, -.06, .74), vec3(.1, -.2, .79), .040), .03);
  return min(min(d, box(p, vec3(.04, -.24, .83), vec3(.17, .018, .028), .009)), capsule(p, vec3(-.12, -.25, .835), vec3(-.32, -.3, .835), .015));
}
float shape(vec3 p) { return KIND == 0. ? person(p) : KIND == 3. ? hooded(p) : dark(p); }

/// The everyday colours of one point. `mark` says how it is written: 7 cloth, 8 skin and hair, 6 as it is.
vec3 dress(vec3 p, vec3 h, float lum, inout float mark) {
  bool black = bit(2);
  vec3 sheen = black ? vec3(.20, .27, .26) * (lum * lum * lum) : vec3(0), own = f[14].rgb;
  if (CARRIES == 4. && p.z > 1.245 && length(p - SHADE) < .44 && abs(length(p - SHADE + vec3(0., 0., .30)) - .40) < .03)
    return (mod(atan(p.x - SHADE.x, p.y - SHADE.y) / 6.2832 * 8., 2.) < 1. ? own : vec3(.88, .88, .84)) * (.42 + .62 * lum);
  if (CARRIES == 6. && length(p - DISC) < .115 && abs(p.y - DISC.y) < .03) {
    mark = 8.;
    return (length(p.xz - DISC.xz) > .07 ? vec3(.95, .95, .92) : f[11].w > .5 ? vec3(.20, .72, .34) : vec3(.86, .22, .18)) * (.55 + .5 * lum);
  }
  if ((HAT == 1. && h.z > 1.245) || (HAT == 2. && h.z > 1.248)) return (f[15].rgb + sheen) * (.40 + .60 * lum);
  if (bit(1) && glasses(h) < .008) { mark = 8.; return vec3(.02, .03, .035) + vec3(.5, .7, .66) * sm((h.z - 1.190) * 60.) * .5; }
  vec3 c;
  if (h.z > 1.095) { mark = 8.; c = h.z > 1.235 || h.y > (bit(0) ? 0. : .035) ? f[11].rgb : f[10].rgb; }
  else if (bit(0) && h.y > .085 && h.z > .95 && abs(h.x) < .08) { mark = 8.; c = f[11].rgb; }
  else if (p.z > 1. && length(p.xy) < .10) c = own;
  else if (CARRIES == 5. && abs(p.x - CASE.x) < .035 && abs(p.y) < .12 && p.z < .56) c = vec3(.42, .27, .15);
  else if (CARRIES == 7. && p.x > .04 && p.y > .16 && p.z > 1.08) { mark = 8.; c = vec3(.70, .74, .78); }
  else if (CARRIES == 2. && p.y < -.222 && p.z > .82) { mark = 6.; return vec3(.62, .86, 1.); }
  else if (CARRIES == 2. && p.y < -.16 && p.z > .8) { mark = 8.; c = f[10].rgb; }
  else if ((CARRIES == 1. && length(p - BAG) < .115 && p.x > .27) || (CARRIES == 3. && p.y > .135 && p.z > .64)) c = own * .8;
  else {
    vec3 a = vec3(p.x / BROAD, p.yz);
    bool palm = p.z < .75 && (length(a - vec3(-.175, 0., .95) - hand(-1., HANDS.x)) < .056 || length(a - vec3(.175, 0., .95) - hand(1., HANDS.y)) < .056);
    if (palm) { mark = 8.; c = f[10].rgb; }
    else if (p.z > f[9].x - .01) { c = f[12].rgb + sheen; if (f[10].w > .5 && mod(p.z / .055, 2.) < 1.) c = mix(c, vec3(.92, .91, .88), .65); }
    else if (p.z < .075) c = vec3(.16, .13, .13);
    else { c = f[13].rgb + (WEARS == 2. ? vec3(0) : sheen * .8); if (WEARS == 2.) mark = 8.; }
  }
  return c * (.42 + .62 * lum);
}
/// Dark cloth with an amber edge, pale face, light shirt, dark tie.
vec3 cloth(vec3 p, vec3 h, float lum, inout float mark) {
  if (glasses(h) < .008) { mark = 8.; return vec3(.03, .01, .01); }
  if (h.z > 1.09 && length(h.xy) < .12) { mark = 8.; return hsl(31., .75, h.z > 1.235 || h.y > .02 ? .05 + .20 * lum : .26 + .46 * lum); }
  if (KIND == 2. && p.y < -.05 && p.z > .72 && p.z < 1.06 && abs(p.x) < .012 + .16 * max(p.z - .72, 0.)) { mark = 8.; return abs(p.x) < .014 ? vec3(.30, .03, .02) : hsl(40., .55, .40 + .40 * lum); }
  return hsl(29., .85, .05 + .36 * lum * lum);
}
const float UNIT = 1.;
float unit() { return SIZE; }
vec3 place() { return vec3(f[0].xy, 0.); }
vec3 local(vec3 d) { float s = sin(f[0].z), c = cos(f[0].z); return vec3(d.x * c - d.y * s, -(d.x * s + d.y * c), d.z); }
vec3 low() { return vec3(-f[16].x, -f[16].y, -.01); }
vec3 high() { return vec3(f[16].x, f[16].z, f[16].w); }
vec2 dist(vec3 p) { return vec2(shape(p), 0.); }
const float NEAR = .0025;
const float PACE = .85;
float words() { return f[9].w; }
float tall() { return 1.36; }
void paint(vec3 p, vec3 dir, float what, out vec3 col, out vec3 glow, out float mark) {
  const vec2 E = vec2(.006, 0.);
  float b = shape(p);
  vec3 n = normalize(vec3(shape(p + E.xyy), shape(p + E.yxy), shape(p + E.yyx)) - b);
  float key = clamp(-n.x * .45 - n.y * .45 + n.z * .7, 0., 1.), rim = pow(max(1. - abs(dot(n, dir)), 0.), 2.2), lum = clamp(.36 + .66 * key + .55 * rim, 0., 1.);
  p = upper(p);
  vec3 h = inHead(p);
  bool agent = KIND > 0., face = KIND == 3. && length(vec3(h.x, (h.y + .07) * .8, h.z - 1.15)) < .072;
  float other = 7.; mark = 7.;
  vec3 amber = agent && KIND < 3. ? cloth(p, h, lum, other) : hsl(31., .88, .09 + .50 * lum);
  // On your side: the same clothes in blue.
  if (agent && bit(3)) amber = amber.zyx * vec3(.45, .95, 1.1) + vec3(0., .05 * lum, 0.);
  col = face ? vec3(.05, .012, .008) : mix(dress(p, h, lum, mark), amber, TURNED);
  if (agent) mark = face ? 8. : other;
  if (KIND == 3. && abs(p.z - .62) < .012 && abs(p.x) < .16) col *= .45;
  if (HELD > 0.) col = mix(col, vec3(.50, .95, .86) * (.25 + .75 * lum), .75 * sm(HELD * 2.));
  col += vec3(.10, .22, .34) * (rim * (n.x * .5 + .5) * (face ? 0. : 1.));
  glow = col * .06;
  // Eyes: two dark points, or red ones that burn.
  vec2 e = vec2(abs(h.x) - .032, h.z - 1.165);
  float r = length(e), bright = agent && KIND < 3. ? .45 : 1.;
  if (h.y < .02 && (agent || !bit(1)) && r < .030) {
    if (agent) { float k = 1. - sm((r - .010 - .010 * AIM) / .012); vec3 red = vec3(1., .30 + .5 * AIM, .18 + .4 * AIM); col = mix(col, red, k * bright); glow += vec3(1., .18, .08) * (k * (1. + 1.6 * AIM) * bright); if (k > .3) mark = 6.; }
    else if (r < .013) col = vec3(.07, .06, .08);
  }
  // While somebody turns, light runs over them.
  if (TURNED > .02 && TURNED < .98) { float k = step(.7, fract(sin(floor(p.z * 17.) * 12.9 + floor(p.x * 23.) * 78.2 + floor(time * 3.) * 37.7) * 43758.5)); col += vec3(1., .66, .2) * k * .7; glow += vec3(1., .5, .15) * k * .4; }
}
#else
// ---- Vehicles, in metres: the nose toward +y, wheels on z = 0.
#define BIKE (f[1].x > .5)
#define LOOK int(f[1].y)
#define SPEED f[1].z
#define ROLL f[2].x
#define DIP f[2].y
#define STEER f[2].z
#define SPIN f[2].w
bool bit(int b) { return (int(f[1].w) >> b & 1) == 1; }
float wheel(vec3 p, vec3 c, float r, float w) { vec2 q = vec2(length(p.yz - c.yz) - r, abs(p.x - c.x) - w); return min(max(q.x, q.y), 0.) + length(max(q, 0.)); }
float block(vec3 p, vec3 c, vec3 s, float r) { return box(p, c, s - r, r); }
vec3 rocked(vec3 p) { float h = p.z - .40; return vec3(p.x - ROLL * h, p.y + DIP * h, p.z + ROLL * p.x - DIP * p.y); }
vec3 steered(float a, vec3 p, vec2 at) { return vec3(at + spin(p.xy - at, a), p.z); }
vec2 car(vec3 road) {
  vec3 p = rocked(road), q = vec3(abs(p.x), p.yz), c = LOOK == 0 ? vec3(-.20, 1.05, 1.42) : LOOK == 1 ? vec3(-.55, 1.40, 1.55) : LOOK == 2 ? vec3(-.35, .95, 1.20) : vec3(-.10, 1.75, 1.85);
  float glass = LOOK == 0 ? .75 : LOOK == 1 ? .35 : LOOK == 2 ? 1.10 : .18;
  float body = block(q, vec3(0., 0., .58 - .05 * sm((p.y - .6) / 1.4)), vec3(.86, 2.08, .30), .14);
  vec3 axle = vec3(.76, p.y > 0. ? 1.30 : -1.28, .33);
  body = max(body, -wheel(q, axle, .40, .30));
  float up = max(p.z - .85, 0.);
  vec3 k = vec3(q.x * (1. + .32 * up), (p.y - c.x) * (1. + glass * up), p.z);
  float house = block(k, vec3(0., 0., (.80 + c.z) * .5), vec3(.74, c.y, (c.z - .80) * .5), .09) * .72;
  vec3 t = vec3(abs(road.x), road.yz);
  if (p.y > 0.) t = steered(STEER * sign(p.x), t, axle.xy);
  float tyre = wheel(t, axle, .33, .12);
  vec2 best = vec2(body, 0.);
  if (house < best.x) best = vec2(house, p.z > c.z - .09 || (abs(k.y) > c.y - .14 && k.x > .62) || abs(k.y - .05) < .05 ? 0. : 1.);
  return tyre < best.x ? vec2(tyre, 2.) : best;
}
vec2 bike(vec3 p) {
  vec3 q = vec3(abs(p.x), p.yz), front = steered(STEER, p, vec2(0., .52)), fq = vec3(abs(front.x), front.yz), at = p.y > .1 ? front : p, axle = vec3(0., p.y > .1 ? .76 : -.72, .33);
  bool low = LOOK % 2 == 0;
  float tyre = max(wheel(at, axle, .31, .055), -wheel(at, axle, .20, .2));
  float skin = min(capsule(vec3(p.x * .8, p.yz), vec3(0., .05, .78), vec3(0., .40, .84), .15), capsule(p, vec3(0., -.15, .74), vec3(0., -.78, low ? .80 : .94), .085));
  if (low) skin = min(skin, capsule(p, vec3(0., .45, .86), vec3(0., .72, .80), .13));
  float iron = min(min(block(p, vec3(0., .05, .47), vec3(.15, .30, .20), .06), capsule(fq, vec3(.09, .76, .33), vec3(.10, .50, .98), .032)), min(capsule(fq, vec3(0., .50, 1.), vec3(.36, .38, 1.02), .028), capsule(q, vec3(.09, -.72, .33), vec3(.10, 0., .42), .04)));
  vec2 best = vec2(skin, 0.);
  if (tyre < best.x) best = vec2(tyre, 2.);
  if (iron < best.x) best = vec2(iron, 3.);
  if (bit(0)) {
    float fast = clamp(SPEED / 3.2, 0., 1.);
    vec3 r = vec3(p.x - ROLL * .22 * max(p.z - .85, 0.), p.yz), rq = vec3(abs(r.x), r.yz), chest = vec3(0., .10 + .10 * fast, 1.38 - .13 * fast);
    float d = min(capsule(r, vec3(0., -.24, .98), chest, .17), length(r - chest - vec3(0., .14 + .08 * fast, .28 - .06 * fast)) - .155);
    vec3 sh = chest + vec3(.20, 0., .02), el = sh + vec3(.13, .12, -.17), knee = vec3(.21, .22, .72), foot = vec3(.19, -.12, .34);
    d = min(d, min(capsule(rq, sh, el, .055), capsule(rq, el, vec3(.31, .38, 1.04), .045)));
    float down = 1. - sm(abs(SPEED) / .35);
    if (p.x < 0.) { knee = mix(knee, vec3(.30, .12, .52), down); foot = mix(foot, vec3(.42, .02, .06), down); }
    d = min(d, min(capsule(q, vec3(.12, -.20, .88), knee, .085), capsule(q, knee, foot, .065)));
    float a = 1. - clamp(SPEED / 1.6, 0., 1.), s = sin(a), c = cos(a);
    vec2 w = r.yz - vec2(-.22, 1.);
    vec3 t = vec3(rq.x, -.22 + w.x * c + w.y * s, 1. + w.y * c - w.x * s);
    float along = clamp((-.26 - t.y) / .78, 0., 1.), fold = .03 * sin(t.x * 14. + SPIN * .5) * along;
    d = min(d, max(max(max(t.x - .17 - .17 * along, abs(t.z - 1.02 + .06 * along - .10 * along * along + fold) - .022), -1.04 - t.y), t.y + .20) * .7);
    if (d < best.x) best = vec2(d, 4.);
  }
  return best;
}
float unit() { return .154; }
vec3 place() { return vec3(f[0].xy, 0.); }
vec3 local(vec3 d) { float s = sin(f[0].z), c = cos(f[0].z), ls = sin(f[0].w), lc = cos(f[0].w); vec2 v = vec2(d.x * c - d.y * s, d.x * s + d.y * c); return vec3(v.x * lc - d.z * ls, v.y, v.x * ls + d.z * lc); }
vec3 high() { return BIKE ? vec3(.80, 1.15, f[3].z) : vec3(1.10, 2.25, f[3].z); }
vec3 low() { vec3 h = high(); return vec3(-h.xy, -.02); }
vec2 dist(vec3 p) { return BIKE ? bike(p) : car(p); }
const float NEAR = .008;
const float PACE = .9;
float words() { return f[3].y; }
float tall() { return 1.4; }
void paint(vec3 p, vec3 dir, float what, out vec3 col, out vec3 glow, out float mark) {
  const vec2 E = vec2(.02, 0.);
  float b = dist(p).x;
  vec3 n = normalize(vec3(dist(p + E.xyy).x, dist(p + E.yxy).x, dist(p + E.yyx).x) - b);
  float key = clamp(n.z * .75 - n.x * .35 - n.y * .25, 0., 1.), rim = pow(max(1. - abs(dot(n, dir)), 0.), 2.5), lum = clamp(.30 + .55 * key + .45 * rim, 0., 1.);
  bool still = !bit(0);
  glow = vec3(0); mark = 7.;
  bool rubber = what == 2.;
  if (rubber) {
    vec3 q = p; float y = p.y > 0. ? (BIKE ? .76 : 1.30) : (BIKE ? -.72 : -1.28);
    if (p.y > 0.) q = BIKE ? steered(STEER, p, vec2(0., .52)) : steered(STEER, p, vec2(.76 * sign(p.x), 1.30));
    vec2 w = q.yz - vec2(y, .33); float r = length(w);
    mark = 8.;
    if (r < .22) col = vec3(.50, .55, .60) * (lum * (r < .06 || abs(sin((atan(w.x, w.y) - SPIN) * 2.5)) < .42 ? 1. : .16));
    else col = vec3(.045, .045, .05) * (1. + lum);
  } else {
    if (!BIKE) p = rocked(p);
    bool front = p.y > 0.; float side = abs(p.x);
    bool lamp = BIKE ? (what == 0. && (p.y > .70 || p.y < -.78)) || (front && what == 3. && p.y > .40 && p.z > .88 && side < .09) : abs(p.y) > 1.96 && side > .42 && side < .80 && p.z > .50 && p.z < .72;
    if (lamp) {
      vec3 c = bit(1) && front ? vec3(1., .30, .12) : front ? vec3(1., .93, .74) : vec3(1., .16, .10);
      float k = still ? .55 : !front && !bit(2) ? .75 : 1.;
      col = c * k; if (!still) { glow = c * (.7 * k); mark = 6.; }
    } else if (what == 1.) { col = vec3(.03, .05, .07) + vec3(.16, .30, .36) * (sm((n.z + .25 - sin(p.y * 1.5 + p.x) * .12) * 1.6) * .7); mark = 8.; }
    else if (what == 3.) { col = vec3(.42, .45, .50) * lum; mark = 8.; }
    else if (what == 4.) col = vec3(.13, .15, .20) * (.5 + 1.4 * lum) + vec3(.10, .30, .34) * rim;
    else {
      bool seam = !BIKE && p.z < .80 && p.z > .38 && (abs(p.y - .72) < .022 || abs(p.y + .42) < .022);
      col = hsl(bit(1) ? 31. : f[3].x, bit(1) ? .88 : .72, .12 + .46 * lum) * (seam ? .45 : 1.);
    }
  }
  // Until somebody rides it, it takes the green of the city.
  if (still) { float l = luma(col), q = clamp((l - .42) / .55, 0., 1.); col = mix(col, mix(vec3(.10, 1.02, .40), vec3(.72, 1.12, .82), q) * l, green); }
}
#endif

void main() {
  vec2 q = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y);
  vec3 ray = normalize(F + R * ((2. * q.x / size.x - 1.) * .86) - U * ((2. * q.y / size.y - 1.) * .86 * aspect));
  float k = unit();
  vec3 o = local(eye - place()) / k, d = local(ray), iv = 1. / (d + vec3(equal(d, vec3(0))) * 1e-6), a = (low() - o) * iv, b = (high() - o) * iv, lo = min(a, b), hi = max(a, b);
  float t = max(max(lo.x, max(lo.y, lo.z)), .01 / k), end = min(hi.x, min(hi.y, hi.z));
  vec2 s = vec2(1., 0.);
  bool hit = false;
  // As fine as one dot of the picture asks for.
  float dot_ = .86 / size.x;
  for (int i = 0; i < 64 && t < end; i++) {
    s = dist(o + d * t);
    if (s.x < max(NEAR, t * dot_)) { hit = true; break; }
    t += s.x * PACE;
  }
  if (!hit) discard;
  vec3 col, glow; float mark;
  paint(o + d * t, d, s.y, col, glow, mark);
  t *= k;
  // The air between, as over the city.
  float x = t / 52.;
  col = mix(vec3(.012, .030, .022), col, exp(-x * sqrt(x)));
  // Letters hang on the top of the shape, so they go along with it.
  vec3 v = place() + vec3(0., 0., tall() * k) - eye;
  float z = max(dot(v, F), .05);
  oCol = vec4(col, t);
  oGlow = vec4(glow, mark);
  oId=floatBitsToUint(vec4(id, dot(v, R) / z / .86 * .5 + .5, .5 - dot(v, U) / z / (.86 * aspect) * .5, words()));
  gl_FragDepth = min(t / 500., 1.);
}
