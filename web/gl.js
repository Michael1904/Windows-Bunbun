// Невеликий WebGL2-рендер: одна напрямлена лампа з м'якою тінню, аналітичне студійне оточення, карта підсвітки клавіш.
// Довжини в міліметрах, y угору, z до користувача.

export const V = {
  sub: (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], add: (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]], mul: (a, s) => [a[0] * s, a[1] * s, a[2] * s],
  dot: (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], cross: (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]],
  norm: (a) => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; }, mix: (a, b, t) => a.map((x, i) => x + (b[i] - x) * t),
};
/** Матриці 4×4 за стовпцями. */
export const M = {
  id: () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1],
  mul(a, b) { const o = new Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3]; return o; },
  move: (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1],
  rot(axis, a) { const c = Math.cos(a), s = Math.sin(a); return axis === 'x' ? [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1] : axis === 'y' ? [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1] : [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; },
  point: (m, p, w = 1) => [0, 1, 2].map((r) => m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r] * w),
  /** Обернена для повороту й зсуву. */
  rigid(m) { const t = [m[12], m[13], m[14]]; const o = [m[0], m[4], m[8], 0, m[1], m[5], m[9], 0, m[2], m[6], m[10], 0, 0, 0, 0, 1]; const p = M.point(o, t); o[12] = -p[0]; o[13] = -p[1]; o[14] = -p[2]; return o; },
  look(eye, at, up = [0, 1, 0]) { const z = V.norm(V.sub(eye, at)), x = V.norm(V.cross(up, z)), y = V.cross(z, x); return M.rigid([...x, 0, ...y, 0, ...z, 0, ...eye, 1]); },
  /** Перспектива зі зсувом центра кадру (sx, sy у частках половини екрана). */
  persp(fov, aspect, n, f, sx = 0, sy = 0) { const t = 1 / Math.tan(fov / 2); return [t / aspect, 0, 0, 0, 0, t, 0, 0, -sx, -sy, (f + n) / (n - f), -1, 0, 0, 2 * f * n / (n - f), 0]; },
  ortho: (r, n, f) => [1 / r, 0, 0, 0, 0, 1 / r, 0, 0, 0, 0, 2 / (n - f), 0, 0, 0, (f + n) / (n - f), 1],
};

const VS = `#version 300 es
layout(location=0) in vec3 aPos; layout(location=1) in vec3 aNor; layout(location=2) in vec2 aUv;
uniform mat4 uModel, uView, uShadow;
out vec3 vPos, vNor, vLocal; out vec2 vUv; out vec4 vSh;
void main(){ vec4 w = uModel*vec4(aPos,1.); vPos = w.xyz; vNor = mat3(uModel)*aNor; vLocal = aPos; vUv = aUv; vSh = uShadow*vec4(w.xyz + normalize(vNor)*.5,1.); gl_Position = uView*w; }`;

const FS = `#version 300 es
precision highp float; precision highp sampler2DShadow;
in vec3 vPos, vNor, vLocal; in vec2 vUv; in vec4 vSh; out vec4 o;
uniform vec3 uEye, uLight, uColor, uEmit, uTint, uHi, uBg; uniform float uTintA, uRough, uMetal, uSpec, uNight, uGlowAmt, uGround, uAlpha, uWeave, uTexOn, uMaskOn;
uniform sampler2D uTex, uGlow; uniform sampler2DShadow uShadowMap; uniform mat4 uKbInv; uniform vec4 uBlob[4]; uniform vec4 uBlobRot[4];
vec3 lin(vec3 c){ return pow(c, vec3(2.2)); }
float soft(vec3 d, vec3 c, float size, float r){ return smoothstep(size - .18 - r*.7, size + .02 + r*.25, dot(d, normalize(c))); }
// Студія: світла стеля, великий софтбокс ліворуч ззаду й вузька смуга праворуч.
vec3 env(vec3 d, float r){
  float up = d.y*.5+.5;
  vec3 day = mix(vec3(.42,.43,.42), vec3(.80,.90,.96), smoothstep(.25-r*.2,.75+r*.2,up));
  day += vec3(1.5,1.42,1.3)*soft(d, vec3(-.55,.75,-.5), .86, r)*(1.-r*.55) + vec3(.75,.85,1.)*soft(d, vec3(.9,.4,.2), .93, r)*(1.-r*.6);
  vec3 night = mix(vec3(.020,.026,.05), vec3(.10,.13,.23), smoothstep(.2,.9,up));
  night += vec3(.75,.85,1.15)*soft(d, vec3(-.55,.75,-.5), .9, r)*(1.-r*.6)*.8 + vec3(.95,.55,.32)*soft(d, vec3(.95,.25,-.1), .94, r)*(1.-r*.6)*.55;
  return mix(day, night, uNight);
}
float shade(float radius){
  vec3 p = vSh.xyz*.5+.5; if(p.x<0.||p.x>1.||p.y<0.||p.y>1.||p.z>1.) return 1.;
  float a = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898,78.233)))*43758.5453)*6.283, s = 0.;
  for(int i=0;i<20;i++){ float r = sqrt((float(i)+.5)/20.)*radius, t = float(i)*2.39996+a; s += texture(uShadowMap, vec3(p.xy+vec2(cos(t),sin(t))*r, p.z-.002)); }
  return s/20.;
}
vec3 tone(vec3 c){ c = max(c, 0.); vec3 x = c*(1.+c*.12)/(1.+c*.42); return pow(x, vec3(1./2.2)); }
void main(){
  if(uGround > .5){
    float sh = shade(.011), wide = shade(.045), ao = 1.;
    for(int i=0;i<4;i++){ vec2 d = vPos.xz-uBlob[i].xy; vec2 r = uBlobRot[i].xy; d = vec2(d.x*r.x+d.y*r.y, -d.x*r.y+d.y*r.x); d = abs(d)-uBlob[i].zw; float e = length(max(d,0.))+min(max(d.x,d.y),0.); if(uBlob[i].z>0.) ao *= 1.-.42*exp(-max(e+2.,0.)/16.); }
    float dark = mix(1., mix(.66,.55,uNight), 1.-(sh*.55+wide*.45))*ao;
    vec3 bg = lin(uBg), c = bg*dark;
    vec3 k = (uKbInv*vec4(vPos,1.)).xyz; vec2 g = clamp(vec2(k.x/304.8, k.z/120.6), -.5, .5);
    float away = length(vec2(k.x/304.8, k.z/120.6)*vec2(304.8,120.6) - g*vec2(304.8,120.6));
    c += textureLod(uGlow, g+.5, 3.).rgb*exp(-max(away-14.,0.)/26.)*uGlowAmt*mix(.05,.12,uNight);
    o = vec4(pow(c, vec3(1./2.2)), 1.); return;
  }
  vec4 t = uTexOn>.5 ? texture(uTex, vUv) : vec4(1.);
  float alpha = uAlpha;
  if(uMaskOn>.5){ float m = t.r; float w = max(fwidth(m), .001); alpha = clamp((m-.5)/w+.5, 0., 1.); if(alpha<.02) discard; t = vec4(1.); }
  vec3 base = lin(t.rgb)*lin(uColor);
  base = mix(base, lin(uTint), uTintA);
  vec3 n = normalize(vNor); vec3 v = normalize(uEye-vPos); if(dot(n,v)<0. && uMaskOn<.5) n = -n;
  float rough = uRough;
  if(uWeave>0.){ vec2 q = vUv*uWeave; float w = sin(q.x*6.283)*sin(q.y*6.283); float fade = clamp(1.-max(fwidth(q.x),fwidth(q.y))*1.6,0.,1.); base *= 1.+w*.22*fade; n = normalize(n + w*.10*fade*vec3(.6,.5,.6)); }
  vec3 l = uLight, h = normalize(l+v), r = reflect(-v,n);
  float nl = max(dot(n,l),0.), nv = max(dot(n,v),.02), nh = max(dot(n,h),0.), sh = shade(.0035);
  float a = rough*rough, d = nh*nh*(a*a-1.)+1., D = a*a/(3.1416*d*d), G = .5/mix(2.*nl*nv, nl+nv, a);
  vec3 f0 = mix(vec3(.04*uSpec), base, uMetal), F = f0+(1.-f0)*pow(1.-max(dot(h,v),0.),5.);
  vec3 Fe = f0+(max(vec3(1.-rough),f0)-f0)*pow(1.-nv,5.)*uSpec;
  vec3 key = mix(vec3(1.9,1.8,1.64), vec3(.80,.90,1.2), uNight);
  vec3 amb = (env(n,1.)*.44+env(vec3(0,1,0),1.)*.10)*mix(1.,2.1,uNight);
  float low = smoothstep(-14., 26., vPos.y);
  vec3 c = base*(1.-uMetal)*(amb*mix(.6,1.,low) + key*nl*sh*.40) + env(r,rough)*Fe*mix(.55,1.,sh) + min(D*G,6.)*F*key*nl*sh;
  // Світло діодів іде з-під ковпачків: сильне біля пластини, згасає догори.
  if(uGlowAmt>0.){
    vec3 k = (uKbInv*vec4(vPos,1.)).xyz; vec2 g = vec2(k.x/304.8+.5, k.z/120.6+.5);
    vec3 led = textureLod(uGlow, g, 0.).rgb*.75+textureLod(uGlow, g, 2.).rgb*.6;
    float fall = exp(-max(k.y,0.)/3.4)*(k.y<12.?1.:0.);
    c += led*fall*uGlowAmt*(base*.75+.25)*mix(.85,1.25,uNight)*(1.-.75*max(n.y,0.)*step(4.,k.y));
  }
  c += uEmit + lin(uHi)*(.16+.9*pow(1.-nv,2.));
  o = vec4(tone(c), alpha);
}`;

const SVS = `#version 300 es
layout(location=0) in vec3 aPos; layout(location=2) in vec2 aUv; uniform mat4 uModel, uShadow; out vec2 vUv; void main(){ vUv = aUv; gl_Position = uShadow*uModel*vec4(aPos,1.); }`;
const SFS = `#version 300 es
precision mediump float; in vec2 vUv; uniform sampler2D uTex; uniform float uMaskOn; void main(){ if(uMaskOn>.5 && texture(uTex,vUv).r<.5) discard; }`;

export class Renderer {
  constructor(canvas) {
    this.canvas = canvas;
    const gl = this.gl = canvas.getContext('webgl2', { antialias: true, alpha: false, powerPreference: 'low-power' });
    if (!gl) throw new Error('WebGL2 недоступний');
    this.main = this.program(VS, FS); this.depth = this.program(SVS, SFS);
    this.white = this.texture(Object.assign(document.createElement('canvas'), { width: 1, height: 1 }));
    this.size = 2048;
    this.shadowTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.shadowTex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, this.size, this.size);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE], [gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    this.fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, this.shadowTex, 0);
    gl.drawBuffers([gl.NONE]);
    // Карта підсвітки: лінійний колір, малюється щокадру з діодів.
    this.glowW = 64; this.glowH = 32;
    this.glowTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.glowTex);
    gl.texStorage2D(gl.TEXTURE_2D, 6, gl.RGBA8, this.glowW, this.glowH);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }

  program(vs, fs) {
    const gl = this.gl, p = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const x = gl.createShader(t);
      gl.shaderSource(x, s); gl.compileShader(x);
      if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(x));
      gl.attachShader(p, x);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    const u = {};
    for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const n = gl.getActiveUniform(p, i).name; u[n.replace('[0]', '')] = gl.getUniformLocation(p, n); }
    return { p, u };
  }

  texture(canvas) {
    const gl = this.gl, t = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    gl.generateMipmap(gl.TEXTURE_2D);
    canvas.width = canvas.height = 0;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const an = gl.getExtension('EXT_texture_filter_anisotropic');
    if (an) gl.texParameterf(gl.TEXTURE_2D, an.TEXTURE_MAX_ANISOTROPY_EXT, 8);
    return t;
  }

  mesh(g, keep) {
    const gl = this.gl, vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    [[g.pos, 3], [g.nor, 3], [g.uv, 2]].forEach(([d, n], i) => {
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(d), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, 0, 0);
    });
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(g.idx), gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    // Геометрія вже у відеокарті; у пам'яті лишаємо її тільки там, де по ній влучає курсор.
    return { vao, n: g.idx.length, geo: keep ? { pos: new Float32Array(g.pos), idx: new Uint32Array(g.idx) } : null };
  }

  /** items: {mesh, model, color, tex, …}; s: {proj, view, eye, light, bg, night, glow, kb, blobs, center, reach}. */
  draw(items, s) {
    const gl = this.gl;
    const shadow = M.mul(M.ortho(s.reach, 1, 1600), M.look(V.add(s.center, V.mul(s.light, 800)), s.center));
    gl.enable(gl.DEPTH_TEST); gl.disable(gl.BLEND);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
    gl.viewport(0, 0, this.size, this.size); gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.useProgram(this.depth.p);
    let u = this.depth.u;
    gl.uniformMatrix4fv(u.uShadow, false, shadow);
    gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(2, 4);
    gl.activeTexture(gl.TEXTURE0); gl.uniform1i(u.uTex, 0);
    for (const i of items) {
      if (i.ground || i.noShadow || i.hidden) continue;
      gl.uniformMatrix4fv(u.uModel, false, i.model); gl.uniform1f(u.uMaskOn, i.mask ? 1 : 0);
      gl.bindTexture(gl.TEXTURE_2D, i.mask ? i.tex : this.white);
      gl.bindVertexArray(i.mesh.vao); gl.drawElements(gl.TRIANGLES, i.mesh.n, gl.UNSIGNED_INT, 0);
    }
    gl.disable(gl.POLYGON_OFFSET_FILL);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(...s.bg, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(this.main.p); u = this.main.u;
    gl.uniformMatrix4fv(u.uView, false, M.mul(s.proj, s.view)); gl.uniformMatrix4fv(u.uShadow, false, shadow); gl.uniformMatrix4fv(u.uKbInv, false, M.rigid(s.kb));
    gl.uniform3fv(u.uEye, s.eye); gl.uniform3fv(u.uLight, s.light); gl.uniform3fv(u.uBg, s.bg); gl.uniform1f(u.uNight, s.night);
    gl.uniform4fv(u.uBlob, s.blobs.flatMap((b) => b.slice(0, 4))); gl.uniform4fv(u.uBlobRot, s.blobs.flatMap((b) => [Math.cos(b[4]), Math.sin(b[4]), 0, 0]));
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.shadowTex); gl.uniform1i(u.uShadowMap, 1);
    gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, this.glowTex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, this.glowW, this.glowH, gl.RGBA, gl.UNSIGNED_BYTE, s.glow); gl.generateMipmap(gl.TEXTURE_2D); gl.uniform1i(u.uGlow, 2);
    gl.activeTexture(gl.TEXTURE0); gl.uniform1i(u.uTex, 0);
    for (const i of items) {
      if (i.hidden) continue;
      const blend = (i.alpha ?? 1) < 1;
      blend ? gl.enable(gl.BLEND) : gl.disable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(!blend);
      i.mask ? gl.enable(gl.SAMPLE_ALPHA_TO_COVERAGE) : gl.disable(gl.SAMPLE_ALPHA_TO_COVERAGE);
      gl.uniformMatrix4fv(u.uModel, false, i.model); gl.uniform3fv(u.uColor, i.color ?? [1, 1, 1]); gl.uniform3fv(u.uEmit, i.emit ?? [0, 0, 0]); gl.uniform3fv(u.uHi, i.hi ?? [0, 0, 0]);
      gl.uniform3fv(u.uTint, i.tint ?? [0, 0, 0]); gl.uniform1f(u.uTintA, i.tint ? i.tintA ?? 0.6 : 0);
      gl.uniform1f(u.uRough, i.rough ?? 0.6); gl.uniform1f(u.uMetal, i.metal ?? 0); gl.uniform1f(u.uSpec, i.spec ?? 1); gl.uniform1f(u.uAlpha, i.alpha ?? 1); gl.uniform1f(u.uWeave, i.weave ?? 0);
      gl.uniform1f(u.uGround, i.ground ? 1 : 0); gl.uniform1f(u.uGlowAmt, i.glow || i.ground ? s.glowAmt : 0); gl.uniform1f(u.uTexOn, i.tex ? 1 : 0); gl.uniform1f(u.uMaskOn, i.mask ? 1 : 0);
      gl.bindTexture(gl.TEXTURE_2D, i.tex ?? this.white);
      gl.bindVertexArray(i.mesh.vao); gl.drawElements(gl.TRIANGLES, i.mesh.n, gl.UNSIGNED_INT, 0);
    }
    gl.depthMask(true); gl.disable(gl.SAMPLE_ALPHA_TO_COVERAGE);
  }
}
