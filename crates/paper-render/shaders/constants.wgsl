// Generated from the Rust constants by `constants()` in src/shader.rs. Do not edit.
// Rewrite: UPDATE_SHADER_CONSTANTS=1 cargo test -p paper-render constants_file

const SURFACE_FRONT: f32 = 0.0;
const SURFACE_BACK: f32 = 1.0;
const SURFACE_RIM: f32 = 2.0;
const MATERIAL_FLOOR: i32 = 0;
const MATERIAL_WALL: i32 = 1;
const MATERIAL_CEILING: i32 = 2;
const MATERIAL_BEAM: i32 = 3;
const MATERIAL_SKYLIGHT: i32 = 4;
const MATERIAL_END_WALL: i32 = 5;
const MATERIAL_WINDOW: i32 = 6;
const MATERIAL_BENCH: i32 = 7;
const MATERIAL_MAT: i32 = 8;
const HALL_START: f32 = -9.0;
const HALL_END: f32 = 111.0;
const HALL_HALF_WIDTH: f32 = 15.0;
const HALL_RIDGE_HEIGHT: f32 = 15.0;
const HALL_BAY: f32 = 6.0;
const SKYLIGHT_HALF_WIDTH: f32 = 2.6;
const SKYLIGHT_MARGIN: f32 = 0.8;
const MAT_CENTRE_X: f32 = -3.5;
const MAT_CENTRE_Z: f32 = 0.0;
const MAT_HALF_X: f32 = 0.3;
const MAT_HALF_Z: f32 = 0.225;
const SHADOW_DEPTH: f32 = 40.0;
const SHADOW_ATLAS_SIZE: f32 = 2048.0;
const HALL_SHADOW_HEIGHT: f32 = 1018.0;
const PLANE_SHADOW_SIZE: f32 = 1024.0;
const PLANE_SHADOW_LEVELS: f32 = 5.0;
const PLANE_SHADOW_LEVEL_STEP: f32 = 4.0;
const PLANE_SHADOW_PAD: f32 = 3.0;
const SHADOW_FOCUS: f32 = 0.1;
const SHADOW_SOFTNESS: f32 = 0.018;
const EXPOSURE: f32 = 0.62;
const CAMERA_NEAR: f32 = 0.01;
const MOTION_ROOM: u32 = 256u;
// A rigid motion: the three rows of the matrix that turns and moves a point.
struct Motion {
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
}
// The motions of a mesh's panels, the last member of `Frame`.
alias Motions = array<Motion, 256>;
