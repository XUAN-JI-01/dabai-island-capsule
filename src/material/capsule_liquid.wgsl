// Pixels are physical screen coordinates. Use the host contour for all four
// dock positions so the optical rim and the interactive window stay aligned.
const DIRECTIONS = array<vec2<f32>, 8>(
    vec2<f32>(1.0, 0.0), vec2<f32>(0.7071, 0.7071),
    vec2<f32>(0.0, 1.0), vec2<f32>(-0.7071, 0.7071),
    vec2<f32>(-1.0, 0.0), vec2<f32>(-0.7071, -0.7071),
    vec2<f32>(0.0, -1.0), vec2<f32>(0.7071, -0.7071)
);

fn material(input: MaterialIn) -> vec4<f32> {
    let p = input.px;
    let sd = body_sdf_exact(p);
    let coverage = 1.0 - smoothstep(-0.65, 0.65, sd);
    if coverage <= 0.0 { return vec4<f32>(0.0); }

    let scale = max(frame.env.z, 0.5);
    let depth = max(-sd, 0.0);
    let radius = max(min(frame.shape.x, min(frame.body.z, frame.body.w) * 0.5), scale);
    let dx = vec2<f32>(scale, 0.0);
    let dy = dx.yx;
    let gradient = vec2<f32>(body_sdf_exact(p + dx) - body_sdf_exact(p - dx),
                             body_sdf_exact(p + dy) - body_sdf_exact(p - dy));
    let normal = gradient / max(length(gradient), 0.001);
    let shoulder = max(2.0 * scale, min(23.0 * scale, radius * 0.95));
    let bevel = 1.0 - smoothstep(0.0, shoulder, depth);
    let breathing = 1.0 + 0.15 * clamp(frame.motion.z, 0.0, 1.0);
    let light = pow(max(0.0, dot(normal, vec2<f32>(-0.60, -0.80))), 2.0);
    let counter = pow(max(0.0, dot(normal, vec2<f32>(0.78, 0.625))), 3.0);
    let lip = exp(-pow((depth / scale - 0.95) / 0.92, 2.0));
    let soft_edge = exp(-depth / (3.8 * scale));
    let reflection = lip * (0.12 + light * 0.50 + counter * 0.22) + soft_edge * light * 0.07;
    let shadow_lip = exp(-pow((depth / scale - 2.5) / 1.35, 2.0));

    // DWM composites a premultiplied neutral face over the actual window.
    // Pair its luminance with the ink decision; keep the optical rim clear.
    if param(0u) > 0.5 {
        let paper = select(0.0, 0.97, frame.motion.y > 0.5);
        let face = mix(0.56, 0.68, frame.shape.y) * (1.0 - bevel * 0.30);
        let base = paper * (1.0 - shadow_lip * 0.15);
        let alpha = face + reflection * (1.0 - face);
        let rgb = base * face * (1.0 - reflection) + reflection;
        return vec4<f32>(vec3<f32>(rgb) * coverage, alpha * coverage);
    }
    let lens_px = p - normal * bevel * bevel * shoulder * 0.83 * breathing;

    let clear = sample_backdrop(lens_px);
    // Two concentric rings preserve a readable interior without a blur surface
    // outside the capsule. Directional highlights follow the same edge normal.
    var soft = clear * 0.20;
    let weights = vec3<f32>(0.2126,0.7152,0.0722);
    var darkest = dot(clear,weights);
    var brightest = darkest;
    let spread = scale * (2.1 + 2.8 * bevel);
    for (var i = 0u; i < 8u; i++) {
        let axis = DIRECTIONS[i] * spread;
        let near_tap = sample_backdrop(lens_px + axis);
        let far_tap = sample_backdrop(lens_px + axis * 2.25);
        soft += near_tap * 0.065 + far_tap * 0.035;
        let near_luma=dot(near_tap,weights);
        let far_luma=dot(far_tap,weights);
        darkest=min(darkest,min(near_luma,far_luma));
        brightest=max(brightest,max(near_luma,far_luma));
    }
    let detail=smoothstep(0.11,0.62,brightest-darkest);
    var color=mix(clear,soft,0.25+0.19*bevel+0.44*detail);
    let luminance=dot(color,weights);
    let light_surface=select(0.0,1.0,frame.motion.y>0.5);
    // Follow the same polarity as native text. Only the part of the sampled
    // desktop that would swallow the foreground needs a contrast correction.
    let light_target=max(luminance,0.64+detail*0.10);
    let dark_target=min(luminance,0.32-detail*0.075);
    let paper=color+(vec3<f32>(1.0)-color)*((light_target-luminance)/max(1.0-luminance,0.001));
    let shade=color*(dark_target/max(luminance,0.001));
    color=mix(shade,paper,light_surface);
    color*=1.0-shadow_lip*(0.065+light_surface*(0.075+0.14*(1.0-light)));
    color=mix(color,vec3<f32>(1.0),reflection*(1.0-0.20*light_surface));
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)) * coverage, coverage);
}
