// The paper: matt, warm white, with fibre grain in paper coordinates, crease
// lines that tell valley from mountain, darkening beside the edge of a layer
// lying on another, and light that shines through thin parts of the sheet.
// Also the ghost: a translucent copy of a plane in the interface's colours.

import package::constants::{EXPOSURE, MOTION_ROOM, SURFACE_BACK, SURFACE_RIM};
import package::frame::{frame, overlay_colour, plane_shadow_only, scene_colour};
import package::light::{
    SKY_COLOUR,
    SUN_COLOUR,
    apply_haze,
    hall_visibility,
    lamp_light,
    skylight,
    sun_visibility_lifted
};
import package::noise::{detail_fade, fbm};

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) paper: vec2<f32>,
    @location(3) edge_distance: f32,
    @location(4) crease: f32,
    @location(5) bend: f32,
    @location(6) layers: f32,
    @location(7) covered: f32,
    @location(8) surface: f32,
    // The index of the vertex's panel, a whole number.
    @location(9) panel: f32,
    // For up to four folds that close over this face: the distance to the
    // crease over the reach of the shade, and how far the fold is closed.
    @location(10) crevice_distance: vec4<f32>,
    @location(11) crevice_depth: vec4<f32>,
    // How far the paper stacked with the surface reaches behind it and in
    // front of it, in metres. A wall (a rim, a joint or a riser) holds the
    // stack's thickness as (-across, across).
    @location(12) stack_reach: vec2<f32>,
}

// A vertex where its panel lies now, in the plane frame.
struct Placed {
    position: vec4<f32>,
    normal: vec4<f32>,
}

fn placed(in: VertexIn) -> Placed {
    let motion = frame.motions[min(u32(in.panel + 0.5), MOTION_ROOM - 1u)];
    let point = vec4<f32>(in.position, 1.0);
    let normal = in.normal;
    return Placed(
            vec4<f32>(dot(motion.x, point), dot(motion.y, point), dot(motion.z, point), 1.0),
            vec4<f32>(
                dot(motion.x.xyz, normal),
                dot(motion.y.xyz, normal),
                dot(motion.z.xyz, normal),
                0.0,
            ),
        );
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) paper: vec2<f32>,
    @location(3) edge_distance: f32,
    @location(4) crease: f32,
    @location(5) bend: f32,
    @location(6) layers: f32,
    @location(7) covered: f32,
    @location(8) surface: f32,
    @location(9) crevice_distance: vec4<f32>,
    @location(10) crevice_depth: vec4<f32>,
    @location(11) stack_reach: vec2<f32>,
}

const FRONT_TINT: vec3<f32> = vec3<f32>(0.84, 0.81, 0.75);
// The back is a little cooler and greyer, as on real copy paper.
const BACK_TINT: vec3<f32> = vec3<f32>(0.80, 0.80, 0.775);
// The cut edge: denser and a little darker than the faces.
const RIM_TINT: vec3<f32> = vec3<f32>(0.70, 0.67, 0.61);
// How far light wraps around the terminator, imitating light that scatters
// inside the paper. Small, so that faces at different angles to the sun
// read as different faces.
const WRAP: f32 = 0.05;
// Share of the light from behind that comes through one sheet, and the share
// each further layer lets through. Copy paper of 80 g/m² passes about a
// third of the light.
const THROUGH: f32 = 0.32;
// The diffuse light on a face that looks down: what the sunlit floor and the
// pale walls send back. Cooler and brighter than the bounce the hall's own
// surfaces get, so that the paper stays white seen from below.
const UNDER_FILL: vec3<f32> = vec3<f32>(0.64, 0.67, 0.72);
const TRANSMIT: f32 = 0.3;
// Width of the line along a crease, in metres.
const CREASE_WIDTH: f32 = 0.0009;
// Darkness at the edge of a layer lying on a face, and inside a closed fold.
const STEP_SHADE: f32 = 0.6;
const CREVICE_SHADE: f32 = 0.5;
// The ghost: the width of its outline on each side of an edge in pixels,
// and how much the light shades its faces.
const GHOST_OUTLINE: f32 = 1.0;
const GHOST_SHADING: f32 = 0.15;
// The ghost sits this fraction of its distance in front of where it is, so
// that it shows over paper it lies on.
const GHOST_LIFT: f32 = 0.002;

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let at = placed(in);
    let world = frame.plane_model * at.position;
    var out: VertexOut;
    out.clip = frame.view_proj * world;
    out.world = world.xyz;
    out.normal = (frame.plane_model * at.normal).xyz;
    out.paper = in.paper;
    out.edge_distance = in.edge_distance;
    out.crease = in.crease;
    out.bend = in.bend;
    out.layers = in.layers;
    out.covered = in.covered;
    out.surface = in.surface;
    out.crevice_distance = in.crevice_distance;
    out.crevice_depth = in.crevice_depth;
    out.stack_reach = in.stack_reach;
    return out;
}

@vertex
fn vs_ghost(in: VertexIn) -> VertexOut {
    let at = placed(in);
    let world = frame.ghost_model * at.position;
    let clip = frame.view_proj * world;
    var out: VertexOut;
    out.clip = vec4<f32>(clip.xy, clip.z * (1.0 + GHOST_LIFT), clip.w);
    out.world = world.xyz;
    out.normal = (frame.ghost_model * at.normal).xyz;
    out.paper = in.paper;
    out.edge_distance = in.edge_distance;
    out.crease = in.crease;
    out.bend = in.bend;
    out.layers = in.layers;
    out.covered = in.covered;
    out.surface = in.surface;
    return out;
}

@vertex
fn vs_shadow(in: VertexIn) -> @builtin(position) vec4<f32> {
    return frame.light_view_proj * frame.plane_model * placed(in).position;
}

// Fibres along the paper's machine direction, a coarser cloudiness, and fine
// speckle, each fading out before it gets finer than a pixel.
fn grain(paper: vec2<f32>, footprint: f32) -> f32 {
    let fibres = fbm(paper * vec2<f32>(1100.0, 2600.0)) - 0.5;
    let speckle = fbm(paper * 4200.0) - 0.5;
    let clouds = fbm(paper * 60.0) - 0.5;
    return 0.05 * fibres * detail_fade(1.0 / 1100.0, footprint)
        + 0.035 * speckle * detail_fade(1.0 / 4200.0, footprint)
        + 0.045 * clouds * detail_fade(1.0 / 60.0, footprint);
}

// How a crease changes the colour of the face beside it: 1 leaves it alone.
// A groove (a valley seen from this face) holds a thin dark line; a ridge (a
// mountain) has a light crest with a fine dark core where the fibres broke.
// A crease that lies flat leaves only a faint line.
fn crease_shade(distance: f32, bend: f32, blur: f32) -> f32 {
    let amount = abs(bend);
    let line = 1.0 - smoothstep(0.0, CREASE_WIDTH + blur, distance);
    let core = 1.0 - smoothstep(0.0, 0.35 * CREASE_WIDTH + blur, distance);
    let crest = smoothstep(0.3 * CREASE_WIDTH, CREASE_WIDTH, distance)
        * (1.0 - smoothstep(CREASE_WIDTH, 2.4 * CREASE_WIDTH + blur, distance));
    let groove = 1.0 - (0.12 + 0.22 * amount) * line;
    let ridge = (1.0 - (0.08 + 0.1 * amount) * core) * (1.0 + 0.07 * amount * crest);
    return mix(groove, ridge, step(0.0, bend));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // Derivatives first, while control flow is still uniform.
    let footprint = length(fwidth(in.paper));
    let edge_blur = fwidth(in.edge_distance);
    let cover_blur = fwidth(in.covered);

    let normal = normalize(in.normal);
    let is_rim = step(SURFACE_RIM - 0.5, in.surface);
    let is_back = step(SURFACE_BACK - 0.5, in.surface) * (1.0 - is_rim);
    let tint = mix(mix(FRONT_TINT, BACK_TINT, is_back), RIM_TINT, is_rim);
    var albedo = tint * (1.0 + grain(in.paper, footprint));

    // Faces: creases, and the shade inside folds that close over the face,
    // deeper near each crease and the further the fold is closed. It reaches
    // as far as the paper that hangs over the face (D66).
    let crease = in.crease * (1.0 - is_rim);
    albedo = albedo * mix(1.0, crease_shade(in.edge_distance, in.bend, edge_blur), crease);
    let inside = in.crevice_depth
        * (1.0 - smoothstep(vec4<f32>(0.0), vec4<f32>(1.0), in.crevice_distance));
    let crevice = max(max(inside.x, inside.y), max(inside.z, inside.w));
    // Beside the edge of a layer lying on this face: a soft step shadow.
    let band = frame.paper.y;
    let step_shade = 1.0 - smoothstep(0.0, band + cover_blur, in.covered);
    // Rims: a fine line where the faces of stacked layers meet.
    let seam_distance = min(in.edge_distance, 1.0 - in.edge_distance);
    let seam = is_rim * (1.0 - smoothstep(0.0, 0.2 + fwidth(in.edge_distance), seam_distance));
    let occlusion = (1.0 - STEP_SHADE * step_shade * step_shade) * (1.0 - CREVICE_SHADE * crevice)
        * (1.0 - 0.3 * seam);

    let sun = frame.sun_direction.xyz;
    let n_dot_l = dot(normal, sun);
    let diffuse = max((n_dot_l + WRAP) / (1.0 + WRAP), 0.0);
    // Light from behind passes this layer and every layer stacked with it.
    let through = max(-n_dot_l, 0.0) * THROUGH * pow(TRANSMIT, max(in.layers - 1.0, 0.0));
    // The shadow is tested on the sun's side of the sheet's own stack, so
    // the stack does not shadow the light that it wraps around or lets
    // through (D82): a surface moves straight across the paper of its stack
    // that lies toward the sun, behind it or in front of it. Then it moves off
    // the paper by two texels of the level read along its normal and one
    // along the light, which clears its own surface at every angle to the
    // sun. A move along the light by the stack over the cosine, as before,
    // went 1 to 2 cm far on a thick nose and passed the wing above a keel.
    // Against a wall's normal lies its own paper: a wall that faces away
    // from the sun moves along its normal mirrored about the light, off its
    // paper and across its stack toward the sun.
    let wall = in.stack_reach.x < 0.0;
    let lit_side = n_dot_l >= 0.0;
    let face_way = select(-normal, normal, lit_side);
    let toward_sun = select(face_way, select(reflect(normal, sun), normal, lit_side), wall);
    let across = select(
            select(in.stack_reach.x, in.stack_reach.y, lit_side),
            in.stack_reach.y,
            wall,
        );
    let plane_shadow = sun_visibility_lifted(
            in.world + toward_sun * across,
            2.0 * toward_sun + sun,
        );
    if plane_shadow_only() {
        return vec4<f32>(overlay_colour(vec3<f32>(plane_shadow), in.clip.xy), 1.0);
    }
    let visibility = plane_shadow * hall_visibility(in.world);

    let fill = mix(UNDER_FILL, SKY_COLOUR, normal.y * 0.5 + 0.5);
    let light = SUN_COLOUR * visibility * (diffuse + through) * mix(1.0, occlusion, 0.6)
        + (fill + skylight(in.world, normal) + lamp_light(in.world, normal)) * occlusion;
    let colour = albedo * light;
    return vec4<f32>(scene_colour(apply_haze(colour, in.world) * EXPOSURE, in.clip.xy), 1.0);
}

// The ghost: its fill, a little darker where it faces away from the sun, with
// the outline along every edge and fold and on the cut edges. Shown on
// screen as given, like an overlay line.
@fragment
fn fs_ghost(in: VertexOut) -> @location(0) vec4<f32> {
    let pixels = in.edge_distance / max(fwidth(in.edge_distance), 1e-9);
    let is_rim = step(SURFACE_RIM - 0.5, in.surface);
    let outline = max(is_rim, 1.0 - smoothstep(GHOST_OUTLINE - 0.5, GHOST_OUTLINE + 0.5, pixels));
    let facing = abs(dot(normalize(in.normal), frame.sun_direction.xyz));
    let fill = frame.ghost_fill.rgb * (1.0 - GHOST_SHADING * (1.0 - facing));
    let colour = mix(fill, frame.ghost_outline.rgb, outline);
    return vec4<f32>(overlay_colour(colour, in.clip.xy), mix(frame.ghost_fill.a, 1.0, outline));
}
