// Enlarges the office by a number that is not whole, such as 1.5. Each pixel of the monitor gets the colors that are below
// it, in the part that each one covers: of three pixels, two are exactly one of the art, and the other is half of each of
// the two beside it.
//
// The filter of the graphics card is not used: it counts in few steps, and beside a light pixel a dark one would get a
// little of it.
//
// The numbers of the bindings are the ones of `FullscreenMaterial` of Bevy. Its sampler, the 1, is the filter.

struct SharpPixels {
    // Of the space of the office, in pixels of the monitor from the corner of the window.
    corner: vec2<f32>,
    // Pixels of the monitor in each one of the art.
    enlarged: f32,
}

// What the camera drew: the art from the corner of the window, with one pixel for each of its own.
@group(0) @binding(0) var office: texture_2d<f32>;
@group(0) @binding(2) var<uniform> sharp: SharpPixels;

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = (position.xy - sharp.corner) / sharp.enlarged;
    // The closest one between two pixels of the art, and how much of this pixel of the monitor is after it.
    let border = round(at);
    let after = clamp((at - border) * sharp.enlarged + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let last = vec2<i32>(textureDimensions(office)) - 1;
    let second = clamp(vec2<i32>(border), vec2<i32>(0), last);
    let first = clamp(vec2<i32>(border) - 1, vec2<i32>(0), last);
    let above = mix(color_at(first.x, first.y), color_at(second.x, first.y), after.x);
    let below = mix(color_at(first.x, second.y), color_at(second.x, second.y), after.x);
    return vec4<f32>(mix(above, below, after.y), 1.0);
}

fn color_at(x: i32, y: i32) -> vec3<f32> {
    return textureLoad(office, vec2<i32>(x, y), 0).rgb;
}
