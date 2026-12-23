// BloodyRAR — Dracula Tonal Surface & Viscous Crimson Lacquer Ripple Shader (WGSL)
// Compiles natively via Blood pkg/shader to DirectX 12, Metal (ARM64), and Vulkan.

struct FluidUniforms {
    resolution: vec2<f32>,
    pointer: vec2<f32>,
    time: f32,
    elevation: f32,
    ripple_strength: f32,
    skin_mode: f32, // 0.0 = Dracula Sang, 1.0 = Obsidienne, 2.0 = Parchemin
};

@group(0) @binding(0) var<uniform> u: FluidUniforms;

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let aspect = vec2<f32>(u.resolution.x / max(u.resolution.y, 1.0), 1.0);
    let p = (uv - u.pointer) * aspect;
    let dist = length(p);

    // Damped harmonic ripple wave across viscous lacquer surface
    let wave = sin(dist * 28.0 - u.time * 3.2) * exp(-dist * 5.4) * u.ripple_strength;
    let meniscus = smoothstep(0.0, 0.35, uv.y) * (0.04 + wave * 0.06);

    let obsidian = vec3<f32>(0.047, 0.035, 0.051);
    let oxblood = vec3<f32>(0.36, 0.055, 0.095);
    let ruby_spec = vec3<f32>(0.78, 0.16, 0.25);

    let tonal = mix(obsidian, oxblood, clamp(u.elevation * 0.12 + meniscus, 0.0, 1.0));
    let specular = ruby_spec * pow(max(0.0, 0.5 + wave), 4.0) * 0.18;

    return vec4<f32>(tonal + specular, 1.0);
}
