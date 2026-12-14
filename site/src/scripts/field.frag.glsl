#version 300 es
precision highp float;
uniform vec2 uRes; uniform float uTime; uniform vec2 uMouse; uniform float uPull;
uniform vec3 uA[12]; uniform vec3 uB[12]; uniform float uMix; uniform vec4 uScrim; uniform float uScale;
out vec4 o;
vec3 lab2lin(vec3 c){
  float l = c.x + .3963377774*c.y + .2158037573*c.z;
  float m = c.x - .1055613458*c.y - .0638541728*c.z;
  float s = c.x - .0894841775*c.y - 1.291485548*c.z;
  l*=l*l; m*=m*m; s*=s*s;
  return vec3(4.0767416621*l - 3.3077115913*m + .2309699292*s, -1.2684380046*l + 2.6097574011*m - .3413193965*s, -.0041960863*l - .7034186147*m + 1.707614701*s);
}
vec3 lin2srgb(vec3 c){ c = clamp(c, 0., 1.); return mix(12.92*c, 1.055*pow(c, vec3(1./2.4)) - .055, step(.0031308, c)); }
vec2 h2(vec2 p){ p = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3))); return -1. + 2.*fract(sin(p)*43758.5453); }
float noise(vec2 p){
  vec2 i = floor(p), f = fract(p), u = f*f*(3.-2.*f);
  return mix(mix(dot(h2(i), f), dot(h2(i+vec2(1,0)), f-vec2(1,0)), u.x),
             mix(dot(h2(i+vec2(0,1)), f-vec2(0,1)), dot(h2(i+vec2(1,1)), f-vec2(1,1)), u.x), u.y);
}
float fbm(vec2 p){ float v = 0., a = .5; mat2 r = mat2(1.6, 1.2, -1.2, 1.6); for (int i = 0; i < 5; i++){ v += a*noise(p); p = r*p; a *= .5; } return v; }
float sdBox(vec2 p, vec2 b, float r){ vec2 q = abs(p) - b + r; return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }
void main(){
  vec2 frag = gl_FragCoord.xy;
  vec2 uv = frag / uRes;
  float asp = uRes.x / uRes.y;
  vec2 p = vec2(uv.x*asp, uv.y) * 1.35;
  float t = uTime;
  vec2 m = vec2(uMouse.x*asp, uMouse.y) * 1.35;
  vec2 d = p - m;
  float fall = exp(-dot(d, d)*2.2);
  float ang = uPull * fall * 1.1;
  p = m + mat2(cos(ang), -sin(ang), sin(ang), cos(ang)) * d;
  p += normalize(d + 1e-4) * fall * uPull * -.12;

  vec2 q = vec2(fbm(p + vec2(0., t*.035)), fbm(p + vec2(5.2, 1.3) - t*.028));
  vec2 r = vec2(fbm(p + 2.6*q + vec2(1.7, 9.2) + t*.05), fbm(p + 2.6*q + vec2(8.3, 2.8) - t*.042));
  float f = fbm(p + 2.2*r);

  /* re-theme wave: palettes swap left to right, broken up by the flow */
  float s = clamp(.62*uv.x + .38*(f*1.2 + .5), 0., 1.);
  float w = clamp((uMix*1.4 - s) / .4, 0., 1.);
  w = w*w*(3.-2.*w);
  vec3 P[12];
  for (int i = 0; i < 12; i++) P[i] = mix(uA[i], uB[i], w);

  float L = P[1].x;
  float light = smoothstep(.45, .7, L);

  vec3 base = mix(P[0], P[1], smoothstep(-.35, .15, f));
  base = mix(base, P[2], smoothstep(.05, .5, f + .25*q.x) * .75);

  /* ribbons: ridged flow lines that carry the palette's hues */
  float rid = 1. - abs(2.*fbm(p*.75 + 1.5*r + vec2(t*.02, -t*.03)) * 1.7);
  rid = clamp(rid, 0., 1.);
  float ribbon = pow(rid, 3.);
  float core = pow(rid, 14.);
  float body = smoothstep(-.15, .75, length(r)*1.1 + .6*f);
  float g = fract(r.x*.75 + q.y*.6 + f*.3 + t*.005) * 6.;
  vec3 hues[7]; hues[0]=P[3]; hues[1]=P[9]; hues[2]=P[5]; hues[3]=P[10]; hues[4]=P[6]; hues[5]=P[8]; hues[6]=P[3];
  int gi = int(floor(g));
  vec3 hue = vec3(0.);
  for (int i = 0; i < 6; i++) if (i == gi) hue = mix(hues[i], hues[i+1], fract(g));
  /* sit hues at a lightness that glows on dark and stays rich on light */
  hue.x = mix(hue.x, mix(.66, .64, light), .3);
  hue.yz *= mix(1.15, 1.05, light);

  /* scrim behind the headline */
  float sd = sdBox(frag - uScrim.xy, uScrim.zw, 40.*uScale);
  float scrim = 1. - smoothstep(-60.*uScale, 170.*uScale, sd);

  float amt = clamp(ribbon*.85 + body*.7, 0., 1.) * mix(.98, .84, light);
  /* on wide screens the right side carries the colour; on tall ones, the top */
  float dir = asp > 1. ? smoothstep(.05, .62, uv.x + .2*uv.y) : smoothstep(.35, .95, uv.y);
  amt *= mix(.35, 1., dir);
  amt *= 1. - .82*scrim;
  vec3 col = mix(base, hue, amt);
  /* bright cores on dark themes, ink cores on light ones */
  col.x += core * (1. - scrim) * mix(.16, -.08, light) * dir;
  /* faint OKLab contour lines */
  float iso = abs(fract(f*9. + .5) - .5) / fwidth(f*9.);
  col.x += (1. - clamp(iso, 0., 1.)) * mix(.025, -.02, light) * (1. - scrim) * dir;
  col = mix(col, P[1], scrim * .5);
  col.x -= (1. - light) * .05 * smoothstep(.5, 1.4, length((uv - vec2(.5))*vec2(1.2, 1.)));

  vec3 rgb = lin2srgb(lab2lin(col));
  rgb += (fract(sin(dot(frag, vec2(12.9898, 78.233)))*43758.5453) - .5) / 255.;
  o = vec4(rgb, 1.);
}
