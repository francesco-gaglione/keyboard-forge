// Vetro: sfondo procedurale + sfocatura separabile + quad arrotondato che campiona lo sfondo sfocato.
struct U {
    rect: vec4<f32>,   // x, y, w, h in pixel (rettangolo del callback)
    p: vec4<f32>,      // raggio px, dark(0/1) per lo sfondo oppure opacità del pannello, tempo, forza
    res: vec4<f32>,    // dimensione bersaglio in px (xy), direzione blur (zw)
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn blob(uv: vec2<f32>, c: vec2<f32>, r: f32) -> f32 {
    let k = smoothstep(r, 0.0, distance(uv, c));
    return k * k;
}

@fragment
fn fs_bg(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / u.res.xy;
    let asp = u.res.x / u.res.y;
    let q = vec2<f32>(uv.x * asp, uv.y);
    let t = u.p.z;
    let dark = u.p.y;
    var c0 = mix(vec3<f32>(0.93, 0.90, 1.0), vec3<f32>(0.07, 0.06, 0.16), dark);
    var c1 = mix(vec3<f32>(0.80, 0.93, 1.0), vec3<f32>(0.04, 0.14, 0.22), dark);
    var col = mix(c0, c1, clamp(uv.y * 0.8 + uv.x * 0.3, 0.0, 1.0));
    let pink = mix(vec3<f32>(1.0, 0.55, 0.75), vec3<f32>(0.75, 0.15, 0.55), dark);
    let teal = mix(vec3<f32>(0.35, 0.85, 0.85), vec3<f32>(0.05, 0.55, 0.65), dark);
    let amber = mix(vec3<f32>(1.0, 0.80, 0.45), vec3<f32>(0.80, 0.45, 0.10), dark);
    // Sfondo calmo: macchie larghe e tenui, deriva lenta (periodo di circa un minuto).
    col = mix(col, pink, blob(q, vec2<f32>(0.35 * asp + 0.03 * sin(t * 0.08), 0.30), 0.7) * 0.45);
    col = mix(col, teal, blob(q, vec2<f32>(0.75 * asp + 0.03 * cos(t * 0.06), 0.70), 0.75) * 0.45);
    col = mix(col, amber, blob(q, vec2<f32>(0.55 * asp, 0.15 + 0.03 * sin(t * 0.05)), 0.55) * 0.35);
    return vec4<f32>(col, 1.0);
}

@fragment
fn fs_blur(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / u.res.xy;
    let step_uv = u.res.zw / u.res.xy;
    var w = array<f32, 5>(0.2270270, 0.1945946, 0.1216216, 0.0540541, 0.0162162);
    var sum = textureSample(tex, samp, uv).rgb * w[0];
    for (var i = 1; i < 5; i = i + 1) {
        let o = step_uv * f32(i);
        sum = sum + textureSample(tex, samp, uv + o).rgb * w[i];
        sum = sum + textureSample(tex, samp, uv - o).rgb * w[i];
    }
    return vec4<f32>(sum, 1.0);
}

fn sdf_round(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - half + vec2<f32>(r, r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

@fragment
fn fs_glass(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let half = u.rect.zw * 0.5;
    let d = sdf_round(pos.xy - (u.rect.xy + half), half, u.p.x);
    let a = clamp(0.5 - d, 0.0, 1.0) * u.p.y;
    var col = textureSample(tex, samp, pos.xy / u.res.xy).rgb;
    // leggero aumento di saturazione, tipico del vetro smerigliato
    let l = dot(col, vec3<f32>(0.299, 0.587, 0.114));
    col = mix(vec3<f32>(l), col, 1.25);
    return vec4<f32>(col * a, a);
}
