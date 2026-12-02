@group(2) @binding(0) var ink_map: texture_2d<f32>;

fn original_paint(input: VertexOutput) -> vec4<f32> {
    let uv = vec2<f32>(abs(input.tex_coord.x), input.tex_coord.y);
    return gamma_from_linear_rgba(textureSample(r_tex_color, r_tex_sampler, uv));
}

fn substrate(input: VertexOutput) -> vec4<f32> {
    let paint = input.color * original_paint(input);
    return select(paint, vec4<f32>(0.0), input.tex_coord.x < 0.0);
}

fn lettering(input: VertexOutput) -> vec4<f32> {
    let paint = original_paint(input);
    if input.tex_coord.x >= 0.0 { return input.color * paint; }
    let cell = vec2<i32>(input.position.xy) / 4;
    let decision = textureLoad(ink_map, cell, 0).r;
    if decision > 0.44 && decision < 0.56 { return input.color * paint; }
    let original = input.color.rgb / max(input.color.a, 0.001);
    let high = max(max(original.r, original.g), original.b);
    let low = min(min(original.r, original.g), original.b);
    let secondary = 1.0 - clamp(abs(2.0 * dot(original, vec3<f32>(0.213,0.715,0.072)) - 1.0), 0.0, 1.0);
    let hue = (original - vec3<f32>(low)) / max(0.001, high - low);
    let accent = smoothstep(0.10, 0.26, high - low);
    let paper_ink = mix(vec3<f32>(0.025,0.036,0.051) + 0.12 * secondary, hue * 0.26, accent);
    let night_ink = mix(vec3<f32>(0.992,0.994,1.0) - 0.075 * secondary, 0.76 + hue * 0.24, accent);
    return vec4<f32>(select(night_ink, paper_ink, decision > 0.5) * input.color.a, input.color.a) * paint;
}

@fragment fn substrate_gamma(i: VertexOutput) -> @location(0) vec4<f32> { return substrate(i); }
@fragment fn substrate_linear(i: VertexOutput) -> @location(0) vec4<f32> {
    let rgba = substrate(i); return vec4<f32>(linear_from_gamma_rgb(rgba.rgb), rgba.a);
}
@fragment fn lettering_gamma(i: VertexOutput) -> @location(0) vec4<f32> { return lettering(i); }
@fragment fn lettering_linear(i: VertexOutput) -> @location(0) vec4<f32> {
    let rgba = lettering(i); return vec4<f32>(linear_from_gamma_rgb(rgba.rgb), rgba.a);
}
