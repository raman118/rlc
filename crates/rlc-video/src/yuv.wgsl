struct Conversion { row0: vec4<f32>, row1: vec4<f32>, row2: vec4<f32>, offset: vec4<f32> }
@group(0) @binding(0) var y_plane: texture_2d<f32>;
@group(0) @binding(1) var u_plane: texture_2d<f32>;
@group(0) @binding(2) var v_plane: texture_2d<f32>;
@group(0) @binding(3) var plane_sampler: sampler;
@group(0) @binding(4) var<uniform> conversion: Conversion;
struct Vertex { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) index: u32) -> Vertex {
    let positions = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    var out: Vertex;
    out.position = vec4(positions[index], 0.0, 1.0);
    out.uv = positions[index] * vec2(0.5, -0.5) + vec2(0.5);
    return out;
}
@fragment fn fs(in: Vertex) -> @location(0) vec4<f32> {
    let yuv = vec3(textureSample(y_plane, plane_sampler, in.uv).r,
        textureSample(u_plane, plane_sampler, in.uv).r,
        textureSample(v_plane, plane_sampler, in.uv).r) + conversion.offset.xyz;
    return vec4(dot(conversion.row0.xyz, yuv), dot(conversion.row1.xyz, yuv), dot(conversion.row2.xyz, yuv), 1.0);
}
