// Native island material. Distances and pointer coordinates are physical pixels.
// The host supplies a clean image of the desktop and its exact docked silhouette.

fn capsule_luma(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

struct ButtonSurface {
    displacement: vec2<f32>,
    reflection: f32,
    shade: f32,
};

fn button_surface(pixel: vec2<f32>, dpi: f32) -> ButtonSurface {
    var surface = ButtonSurface(vec2<f32>(0.0), 0.0, 0.0);
    for (var i = 0u; i < min(16u, frame.count.x); i++) {
        let rect = frame.ctl_rect[i];
        let shape = frame.ctl_shape[i];
        let spring = frame.ctl_spring[i];
        let half_size = rect.zw * 0.5 * spring.z;
        let local = pixel - (rect.xy + rect.zw * 0.5 + spring.xy);
        if (any(abs(local) > half_size + vec2<f32>(dpi))) {
            continue;
        }
        let boundary = rr_sdf(local, half_size, min(shape.x * spring.z, min(half_size.x, half_size.y)));
        let cover = clamp(0.5 - boundary, 0.0, 1.0);
        if (cover > 0.0) {
            let rim = 1.0 - smoothstep(0.0, 1.2 * dpi, -boundary);
            let hover = shape.z;
            let press = shape.w;
            let amount = mix(0.32, 1.0, shape.y) * cover;
            // The same press spring positions the native icon above this little lens.
            surface.displacement = (spring.xy * 0.65 - local * (0.025 + 0.045 * press)) * amount;
            surface.reflection = amount * (0.027 + hover * 0.044 + rim * (0.13 + 0.10 * press));
            surface.shade = amount * (0.038 + 0.055 * press);
        }
    }
    return surface;
}

fn material(input: MaterialIn) -> vec4<f32> {
    let pixel = input.px;
    let distance = body_sdf_exact(pixel);
    // Take derivatives before clipping so adjacent fragments agree on the edge.
    let gradient = vec2<f32>(dpdx(distance), dpdy(distance));
    let coverage = clamp(0.5 - distance / max(0.8, abs(gradient.x) + abs(gradient.y)), 0.0, 1.0);
    if (coverage == 0.0) {
        return vec4<f32>(0.0);
    }

    let dpi = max(frame.env.z, 0.5);
    let short_side = min(frame.body.z, frame.body.w);
    let opening = clamp(frame.shape.y, 0.0, 1.0);
    let flex = clamp(frame.motion.z, 0.0, 1.0);
    let bevel = max(1.0, min(0.41 * short_side, (8.5 + 12.0 * opening + 4.0 * flex) * dpi));
    let depth = max(0.0, -distance);
    let bevel_position = clamp(1.0 - depth / bevel, 0.0, 1.0);
    let incline = bevel_position * bevel_position * (3.0 - 2.0 * bevel_position);
    let outward = gradient / max(0.001, length(gradient));
    let normal = normalize(vec3<f32>(outward * incline * (1.7 + 0.5 * flex), 1.0));
    // Retrace a viewing ray through the rounded cap into the planar desktop beneath it.
    let ray = refract(vec3<f32>(0.0, 0.0, -1.0), normal, 1.0 / 1.46);
    let thickness = bevel * (0.74 + 0.53 * sqrt(1.0 - bevel_position));
    let centre = frame.body.xy + 0.5 * frame.body.zw;
    let focus = (centre - pixel) * (0.028 + 0.012 * flex);
    let button = button_surface(pixel, dpi);
    let sample_pos = pixel + focus + ray.xy * (thickness / max(0.1, -ray.z)) + button.displacement;
    let spread = dpi * (0.85 + 0.62 * opening + 1.1 * incline);
    // The disc of a small aperture suppresses desktop subpixel fringing under text.
    let aperture_a = vec2<f32>(0.91, 0.41) * spread;
    let aperture_b = vec2<f32>(-0.41, 0.91) * spread;
    var rgb = 0.40 * sample_backdrop(sample_pos) + 0.15 * (
        sample_backdrop(sample_pos + aperture_a) + sample_backdrop(sample_pos - aperture_a)
        + sample_backdrop(sample_pos + aperture_b) + sample_backdrop(sample_pos - aperture_b));
    if (incline > 0.02) {
        let spectrum = outward * (1.15 * dpi * incline);
        rgb.r = mix(rgb.r, sample_backdrop(sample_pos - spectrum).r, 0.62);
        rgb.b = mix(rgb.b, sample_backdrop(sample_pos + spectrum).b, 0.62);
    }

    // Preserve uniform desktop colors. Locally moderate patches that would conflict
    // with the host's current text color, especially on a mixed light/dark wallpaper.
    let tone = capsule_luma(rgb);
    let light_surface = clamp(frame.motion.y, 0.0, 1.0);
    let lower = rgb * min(1.0, 0.69 / max(tone, 0.001));
    let raised = rgb + (vec3<f32>(1.0) - rgb) * max(0.0, (0.47 - tone) / max(1.0 - tone, 0.001));
    let mismatch = smoothstep(0.18, 0.56, abs(tone - frame.env.y));
    rgb = mix(rgb, mix(lower, raised, light_surface), mismatch * (0.72 + 0.20 * opening));
    // Shorter paths through the bevel transmit more of the plate than the thick middle.
    let transmittance = mix(mix(0.80, 0.93, light_surface), 0.95, bevel_position);
    rgb = rgb * transmittance + vec3<f32>(mix(0.011, 0.052, light_surface) * (1.0 - bevel_position));

    let lamp = normalize(vec2<f32>(-0.48, -0.88));
    let facing = dot(outward, lamp);
    let key = max(facing, 0.0);
    let bounce = max(-facing, 0.0);
    let hairline = 1.0 - smoothstep(0.2 * dpi, 1.32 * dpi, depth);
    let shoulder = exp(-depth / max(2.0 * dpi, bevel * 0.53));
    var glint = hairline * (0.18 + 0.30 * key + 0.11 * bounce);
    glint += shoulder * (0.061 + 0.107 * key * key);
    if (all(frame.shape.zw >= vec2<f32>(0.0))) {
        let delta = (pixel - frame.shape.zw) / (60.0 * dpi);
        glint += exp(-dot(delta, delta)) * incline * 0.078;
    }
    // An inner shadow on the opposite face keeps the contour visible on white.
    let shade = hairline * (0.11 + 0.20 * bounce) + shoulder * (0.024 + 0.08 * bounce);
    rgb *= 1.0 - shade - button.shade;
    rgb = mix(rgb, vec3<f32>(1.0), clamp(glint + button.reflection, 0.0, 0.72));
    // Protected or unavailable source windows remain visible through the OS
    // compositor. Paint only the glass rim and a legible translucent wash there.
    let sample_uv = clamp(sample_pos / frame.tex.xy, vec2<f32>(0.0), vec2<f32>(1.0));
    let available = textureSampleLevel(backdrop, backdrop_sampler, sample_uv, 0.0).a;
    let rim_alpha = clamp(0.22 + shade + glint, 0.0, 0.84);
    let pass_through = vec4<f32>(vec3<f32>(glint * 0.8), rim_alpha);
    return mix(pass_through, vec4<f32>(rgb, 1.0), available) * coverage;
}
