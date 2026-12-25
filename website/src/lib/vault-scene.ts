// Draws the containment vault as one live scene. All coordinates are pixels of
// assets/containment-vault.webp (1536 × 1024, y down), so the light, liquid,
// cables and creature stay registered to the artwork at every viewport size.
export const art = { width: 1536, height: 1024 };
export const tank = { left: 958, right: 1214, top: 304, bottom: 630 };
export const spriteScale = 4;

const vertex = `#version 300 es
in vec2 corner;
void main() { gl_Position = vec4(corner, 0, 1); }`;

const fragment = `#version 300 es
precision highp float;
uniform sampler2D vault;
uniform sampler2D creature;
uniform float time;
uniform vec3 power;    // left lamp, right lamp, tank
uniform vec2 body;     // creature's top left corner
uniform vec3 tap;      // where the glass was tapped, seconds since
uniform float surge;   // seconds since the last power fault
out vec4 color;

const vec3 LIME = vec3(.79, .96, .28);
const vec4 TANK = vec4(958, 304, 1214, 630);

float hash(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * .1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x),
             mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float cloud(vec2 p) { return noise(p) * .55 + noise(p * 2.1 + 7.) * .3 + noise(p * 4.3 + 3.) * .15; }
float bayer2(vec2 a) { a = floor(a); return fract(a.x / 2. + a.y * a.y * .75); }
float bayer(vec2 a) { return bayer2(a * .25) * .0625 + bayer2(a * .5) * .25 + bayer2(a); }
float span(float a, float b, float soft, float v) {
  return smoothstep(a - soft, a + soft, v) * (1. - smoothstep(b - soft, b + soft, v));
}

// Light fans out below each lamp and swings slowly.
float beam(vec2 p, vec2 lamp, float swing) {
  vec2 d = p - lamp;
  if (d.y < 0.) return 0.;
  float angle = abs(atan(d.x, d.y) - swing);
  return (1. - smoothstep(.08, .3, angle)) * (1. - smoothstep(180., 800., length(d)));
}

float steam(vec2 p, vec2 source, float height, float lean, float seed) {
  float h = (source.y - p.y) / height;
  if (h < 0. || h > 1.) return 0.;
  float width = mix(12., 78., h);
  float x = (p.x - source.x - lean * h * h) / width;
  float puff = cloud(vec2(p.x * .03 + seed, p.y * .022 + time * .95));
  float pulse = .7 + .3 * sin(time * .7 + seed);
  return smoothstep(.22, .56, puff) * (1. - smoothstep(.3, 1., abs(x)))
    * (1. - h) * smoothstep(0., .07, h) * pulse;
}

float bubble(vec2 p, float i, float seed) {
  float a = hash(vec2(i, seed)), b = hash(vec2(seed, i + 9.));
  float rise = fract(time * mix(.07, .2, b) + a);
  vec2 at = vec2(mix(980., 1192., hash(vec2(i * 3.1, seed + 2.))), mix(622., 316., rise));
  at.x += sin(time * 1.8 + a * 20.) * 7.;
  at = floor(at / 2.) * 2.;
  float r = mix(3., 8.5, b * b), d = length(p - at);
  float ring = step(d, r) * step(r - 2.6, d);
  float glint = step(length(p - at - vec2(-r * .35)), 1.8);
  return max(ring * .7, glint) * smoothstep(0., .06, rise) * (1. - smoothstep(.94, 1., rise));
}

float drip(vec2 p, vec2 from, float floorY, float period, float seed) {
  float t = mod(time + seed, period);
  float y = from.y + 430. * t * t;
  if (y < floorY) return step(abs(p.x - from.x), 1.5) * step(abs(p.y - y), 5.);
  float s = t - sqrt((floorY - from.y) / 430.);
  if (s > .35) return 0.;
  vec2 d = vec2(abs(p.x - from.x) - 46. * s, p.y - floorY + 70. * s - 260. * s * s);
  return step(max(abs(d.x), abs(d.y)), 2.);
}

void main() {
  vec2 pixel = vec2(gl_FragCoord.x, ${art.height}. - gl_FragCoord.y);
  vec2 p = floor(pixel / 2.) * 2. + 1.;
  float grain = bayer(pixel / 2.);

  // Hanging cables: fixed at both ends, slack in the middle.
  vec2 shift = vec2(0);
  float hang = sin(clamp((p.y - 84.) / 312., 0., 1.) * 3.1416);
  shift.x += sin(time * 1.1) * 8. * hang * span(828., 908., 22., p.x);
  shift.x += sin(time * .95 + 1.8) * 8. * hang * span(1258., 1312., 20., p.x);
  shift.y += sin(time * .8 + p.x * .012) * 7. * span(225., 415., 26., p.x) * span(24., 205., 24., p.y);
  // The reflection on the wet grating.
  float wet = span(1000., 1172., 34., p.x) * smoothstep(828., 860., p.y);
  shift.x += sin(p.y * .16 - time * 2.6) * 5. * wet;

  bool inTank = p.x > TANK.x && p.x < TANK.z && p.y > TANK.y && p.y < TANK.w;
  float ripple = 0.;
  if (inTank && tap.z < 1.6) {
    float d = distance(p, tap.xy) - tap.z * 260.;
    ripple = exp(-d * d / 420.) * (1. - tap.z / 1.6);
    shift += normalize(p - tap.xy + .01) * ripple * 9.;
  }

  vec3 base = texture(vault, (pixel + floor(shift + .5)) / vec2(${art.width}, ${art.height})).rgb;

  // Green pixels are the ones the lamps and tank light, so only they lose power.
  float lit = smoothstep(-.02, .1, (base.g - max(base.r, base.b)) / max(base.g, .02));
  vec3 near = vec3(
    exp(-dot(p - vec2(925, 120), p - vec2(925, 120)) / 60000.),
    exp(-dot(p - vec2(1240, 120), p - vec2(1240, 120)) / 60000.),
    exp(-dot(p - vec2(1086, 520), p - vec2(1086, 520)) / 150000.) + .05);
  float level = dot(near, power) / (near.x + near.y + near.z);
  vec3 c = base * mix(1., level, mix(.35, 1., lit));

  // Lamp beams pick out the chamber wall and the dust drifting through them.
  float chamber = span(575., 1500., 30., p.x) * span(80., 830., 14., p.y);
  float rays = beam(p, vec2(925, 105), -.3 + sin(time * .43) * .42) * power.x
             + beam(p, vec2(1240, 105), .3 + sin(time * .37 + 2.) * .42) * power.y;
  rays *= chamber;
  float stepped = floor(rays * 5. + grain) / 5.;
  if (!inTank) {
    c *= 1. + stepped * 1.15;
    c += LIME * stepped * .035;
  }
  vec2 drift = p + vec2(time * 9. + sin(time * .5) * 12., -time * 6.);
  vec2 cell = floor(drift / 46.);
  vec2 mote = (cell + .15 + .7 * vec2(hash(cell), hash(cell + 40.))) * 46.;
  float dust = step(max(abs(drift.x - mote.x), abs(drift.y - mote.y)), 1.6)
    * (.5 + .5 * sin(time * 1.7 + hash(cell + 5.) * 40.));
  c += LIME * dust * chamber * (.12 + rays * .75);

  if (inTank) {
    vec2 l = vec2((p.x - 1086.) / 128., (p.y - TANK.y) / (TANK.w - TANK.y));
    // Slow convection, with brighter threads sinking from the lamp in the cap.
    float swirl = cloud(vec2(p.x * .017 + sin(p.y * .013 + time * .5) * .9, p.y * .013 + time * .34));
    float thread = noise(vec2(p.x * .11, p.y * .012 - time * .8));
    float flow = .55 + swirl * .95 + smoothstep(.62, .9, thread) * .5 * (1. - l.y);
    c *= floor(flow * 9. + grain) / 9.;
    for (float i = 0.; i < 14.; i++) c += LIME * bubble(p, i, 4.) * .5 * power.z;

    vec2 texel = floor((pixel - body) / ${spriteScale}.);
    vec2 shade = floor((pixel - body - vec2(6, 9)) / ${spriteScale}.);
    if (all(greaterThanEqual(shade, vec2(0))) && all(lessThan(shade, vec2(64))))
      c *= 1. - .5 * texelFetch(creature, ivec2(shade), 0).a;
    if (all(greaterThanEqual(texel, vec2(0))) && all(lessThan(texel, vec2(64)))) {
      vec4 s = texelFetch(creature, ivec2(texel), 0);
      // The eye makes its own light and stays on when the tank fails.
      float eye = smoothstep(.0, .2, s.g - s.b) * step(s.r * .95, s.g)
        * step(distance(texel, vec2(32, 29)), 11.);
      vec3 skin = s.rgb * mix(.3, 1., clamp(power.z, 0., 1.)) * (.86 + swirl * .32);
      c = mix(c, mix(skin, s.rgb, eye), s.a);
    }
    for (float i = 0.; i < 5.; i++) c += LIME * bubble(p, i, 21.) * .75 * power.z;
    c += LIME * ripple * .35;
  }

  c *= 1. + wet * lit * (noise(vec2(p.x * .05, p.y * .09 - time * 1.9)) - .4) * 1.5;

  float mist = steam(p, vec2(238, 800), 430., 150., 2.) * .85;
  c = mix(c, vec3(.36, .29, .43), floor(mist * 8. + grain) / 8. * .95);
  float vapor = steam(p, vec2(848, 624), 270., -70., 5.) + steam(p, vec2(1336, 624), 270., 60., 8.);
  c = mix(c, vec3(.47, .57, .27) * (.4 + .6 * power.z), floor(min(vapor * 1.4, 1.) * 8. + grain) / 8. * .75);

  float water = drip(p, vec2(171, 300), 648., 3.9, 0.) + drip(p, vec2(41, 160), 640., 5.3, 2.)
    + drip(p, vec2(741, 74), 838., 4.7, 1.);
  c += vec3(.44, .38, .52) * min(water, 1.);

  // A fault throws sparks from the cable joint on the tank's collar.
  if (surge < 1.5) {
    vec2 joint = vec2(934, 338);
    float flash = exp(-dot(p - joint, p - joint) / 9000.) * (1. - smoothstep(0., .5, surge));
    c *= 1. + floor(flash * 5. + grain) / 5. * 3.;
    for (float i = 0.; i < 18.; i++) {
      float a = hash(vec2(i, 3)), b = hash(vec2(i, 8)), life = mix(.5, 1.4, b);
      if (surge > life) continue;
      vec2 v = vec2(mix(-230., 60., a), mix(-190., 40., hash(vec2(i, 5))));
      vec2 at = joint + v * surge + vec2(0, 330) * surge * surge;
      float size = mix(3., 1., surge / life);
      if (max(abs(p.x - at.x), abs(p.y - at.y)) <= size) c = mix(vec3(1, 1, .82), LIME, surge / life);
    }
  }

  color = vec4(c, 1);
}`;

export interface SceneState {
  time: number;
  power: [number, number, number];
  body: [number, number];
  tap: [number, number, number];
  surge: number;
}

// Returns undefined when WebGL 2 is unavailable; callers keep the still artwork.
export function createScene(canvas: HTMLCanvasElement, vault: TexImageSource, creature: HTMLCanvasElement) {
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false });
  if (!gl) return;

  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
    const shader = gl.createShader(type);
    if (!shader) return;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    console.error('Vault scene:', gl.getProgramInfoLog(program),
      ...(gl.getAttachedShaders(program) ?? []).map((shader) => gl.getShaderInfoLog(shader)));
    return;
  }
  gl.useProgram(program);

  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const corner = gl.getAttribLocation(program, 'corner');
  gl.enableVertexAttribArray(corner);
  gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);

  // Uploads to the active unit; the creature's unit is bound last and stays active.
  const upload = (source: TexImageSource) =>
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
  for (const [unit, name, source] of [[0, 'vault', vault], [1, 'creature', creature]] as const) {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const filter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, filter, gl.NEAREST);
    for (const wrap of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, wrap, gl.CLAMP_TO_EDGE);
    upload(source);
    gl.uniform1i(gl.getUniformLocation(program, name), unit);
  }

  const at = Object.fromEntries(['time', 'power', 'body', 'tap', 'surge']
    .map((name) => [name, gl.getUniformLocation(program, name)]));
  return (state: SceneState) => {
    upload(creature);
    gl.uniform1f(at.time, state.time);
    gl.uniform3fv(at.power, state.power);
    gl.uniform2fv(at.body, state.body);
    gl.uniform3fv(at.tap, state.tap);
    gl.uniform1f(at.surge, state.surge);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
}
