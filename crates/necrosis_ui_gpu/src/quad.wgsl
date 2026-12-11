struct Shape {
    rect: vec4<f32>,
    color: vec4<f32>,
    end_color: vec4<f32>,
    gradient: vec4<f32>,
    radius: f32,
    parent: u32,
    blur: f32,
    atlas: u32,
}

@group(0) @binding(0) var<storage, read> quads: array<Shape>;
@group(0) @binding(1) var<storage, read> clips: array<Shape>;
@group(0) @binding(2) var<uniform> viewport: vec4<f32>;
@group(0) @binding(3) var glyph_atlas: texture_2d<f32>;
@group(0) @binding(4) var color_atlas: texture_2d<f32>;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) quad: u32,
}

@vertex
fn vertex(@builtin(vertex_index) vertex_index: u32, @builtin(instance_index) quad: u32) -> Vertex {
    var corners = array(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let shape = quads[quad];
    let rect = shape.rect;
    let margin = vec2(shape.blur);
    let point = rect.xy - margin + (rect.zw + 2.0 * margin) * corners[vertex_index];
    let ndc = point / viewport.xy * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    return Vertex(vec4(ndc, 0.0, 1.0), quad);
}

fn coverage(shape: Shape, point: vec2<f32>) -> f32 {
    if any(shape.rect.zw <= vec2(0.0)) {
        return 0.0;
    }
    let half_size = shape.rect.zw * 0.5;
    let radius = min(shape.radius, min(half_size.x, half_size.y));
    let q = abs(point - shape.rect.xy - half_size) - half_size + vec2(radius);
    let distance = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    if shape.blur > 0.0 {
        return 1.0 - smoothstep(-shape.blur, shape.blur, distance);
    }
    return clamp(0.5 - distance, 0.0, 1.0);
}

@fragment
fn fragment(vertex: Vertex) -> @location(0) vec4<f32> {
    let shape = quads[vertex.quad];
    let glyph = shape.atlas != 0xffffffffu;
    var opacity = select(coverage(shape, vertex.position.xy), 1.0, glyph);
    var clip = shape.parent;
    loop {
        if clip == 0xffffffffu || opacity == 0.0 {
            break;
        }
        let mask = clips[clip];
        opacity = min(opacity, coverage(mask, vertex.position.xy));
        clip = mask.parent;
    }
    var color = shape.color;
    if any(shape.gradient.zw != vec2(0.0)) {
        let t = clamp(dot(vertex.position.xy - shape.gradient.xy, shape.gradient.zw), 0.0, 1.0);
        color = mix(color, shape.end_color, t);
    }
    if glyph && opacity > 0.0 {
        let atlas_origin = vec2<i32>(i32(shape.atlas & 0xffffu), i32((shape.atlas >> 16u) & 0x7fffu));
        let pixel = vec2<i32>(floor(vertex.position.xy - shape.rect.xy));
        let texel = atlas_origin + pixel;
        if (shape.atlas & 0x80000000u) != 0u {
            let embedded = textureLoad(color_atlas, texel, 0);
            let alpha = embedded.a * shape.color.a * opacity;
            return vec4(embedded.rgb * alpha, alpha);
        }
        opacity *= textureLoad(glyph_atlas, texel, 0).r;
    }
    return color * opacity;
}
