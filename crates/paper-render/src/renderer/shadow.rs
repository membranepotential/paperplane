//! The sun and the shadow atlas: one depth texture that holds the hall's
//! fixed map (D67) and the plane's map in five levels (D33), the light's
//! projections into them, and where each part lies in the atlas. Pure
//! functions of the plane's box; the shadow pass in [`super`] draws them.
//! The constants here reach the shaders through `shader.rs`, so the Rust
//! and WESL sides cannot disagree.

use glam::dcamera::rh::{proj::directx, view::look_at_mat4};
use glam::{DMat4, DVec4};
use paper_geom::{DVec2, DVec3};

use crate::hall::HALL;

/// Side of the one depth texture that holds both shadow maps, in texels:
/// the largest WebGL2 allows. One texture rather than two keeps the shading
/// bind group small; with two depth textures in it, wgpu 30 on OpenGL read
/// each map in place of the other.
pub(crate) const SHADOW_ATLAS_SIZE: u32 = 2048;

/// The hall's shadow map: the top rows of the atlas, its full width. The
/// plane's levels take the rows below, the finest with its pad on both
/// sides.
pub(crate) const HALL_SHADOW_HEIGHT: u32 = SHADOW_ATLAS_SIZE - PLANE_SHADOW_SIZE - 2 * PLANE_SHADOW_PAD;

/// The plane's shadow map: a square below the hall's, at the left. The map
/// is fitted to the plane, so a 30 cm plane gets texels of about 0.4 mm.
pub(crate) const PLANE_SHADOW_SIZE: u32 = 1024;

/// The plane's shadow map is drawn this many times, each level with
/// [`PLANE_SHADOW_LEVEL_STEP`] times larger texels than the one before, side
/// by side in the atlas (see [`PlaneShadowLevel`]). A wide penumbra reads
/// a coarse level with the same few comparisons a narrow one reads a fine
/// level with: soft without noise. Five levels span texels from 0.4 mm to
/// 11 cm for a plane of 30 cm, so its penumbra keeps growing with the
/// height up to about 13 m (D33).
pub(crate) const PLANE_SHADOW_LEVELS: u32 = 5;

pub(crate) const PLANE_SHADOW_LEVEL_STEP: u32 = 4;

/// Texels of empty map around each level of the plane's map, so that a
/// receiver just outside the box the plane is drawn in still gets its share
/// of the blur: the widest filter, 3 × 3 comparisons that each mix four
/// texels, reaches two texels past its point, and a lookup stays half a
/// texel inside its part of the atlas.
pub(crate) const PLANE_SHADOW_PAD: u32 = 3;

/// Texels along a side of the coarsest level of the plane's map.
const PLANE_SHADOW_COARSEST: u32 = PlaneShadowLevel::COARSEST.side();

/// Half the side of the plane's shadow map over the radius of the plane:
/// room for the snap of the map to the texels of its coarsest level, which
/// moves the plane off the map's middle by up to half such a texel. With
/// `n` texels on a side of that level, half a texel is `1/n` of the half
/// side, so the plane fits when the half side is `n / (n - 1)` radii.
const PLANE_SHADOW_MARGIN: f64 = PLANE_SHADOW_COARSEST as f64 / (PLANE_SHADOW_COARSEST as f64 - 1.0);

const _: () = assert!(PLANE_SHADOW_COARSEST >= 2, "the coarsest level needs room around the plane");

const _: () = assert!(
    PlaneShadowLevel::COARSEST.corner()[0] + PLANE_SHADOW_COARSEST + PLANE_SHADOW_PAD <= SHADOW_ATLAS_SIZE,
    "the plane's levels fit beside each other in the atlas"
);

/// Depth of the plane shadow map's box along the light, in metres. Deep
/// enough to reach the floor from a plane under the ridge.
pub(crate) const SHADOW_DEPTH: f64 = 40.0;

/// The depth in the plane's shadow map at which the middle of the plane
/// lies: near the light's end of the box, because all that receives the
/// plane's shadow lies behind the plane.
pub(crate) const SHADOW_FOCUS: f64 = 0.1;

/// Width of the plane's penumbra per metre between plane and receiver: tight
/// on the paper and under a plane that lies, soft under one in flight.
pub(crate) const SHADOW_SOFTNESS: f64 = 0.018;

/// Unit vector toward the key light: high, from behind the thrower and from
/// the left (-Z), so shadows fall forward and to the right, where the start
/// view sees them.
pub fn sun_direction() -> DVec3 {
    DVec3::new(-0.8, 1.0, -0.6).normalize()
}

/// World to the plane shadow map's clip space: an orthographic box of half
/// side `half_extent` around `focus`, looking along the light. `focus` lands
/// at depth [`SHADOW_FOCUS`].
pub(super) fn light_view_projection(focus: DVec3, half_extent: f64) -> DMat4 {
    let sun = sun_direction();
    let eye = focus + sun * SHADOW_DEPTH * SHADOW_FOCUS;
    // The light never shines along X, so X serves as "up".
    let view = look_at_mat4(eye, focus, DVec3::X);
    let e = half_extent;
    directx::orthographic(-e, e, -e, e, 0.0, SHADOW_DEPTH) * view
}

/// The focus and the half side of the plane's shadow map for a plane in a
/// ball of `radius` around `centre`, whose frame has its origin at `origin`.
///
/// The side takes one of a few sizes per doubling, and the focus is the
/// point nearest to `centre` on a grid of the coarsest level's texels across
/// the light that moves with the plane. So the plane keeps its place on
/// the texels of every level while it flies, and while a fold turns, as long
/// as its middle stays on the same texel of the coarsest level; its shadow
/// keeps its size and darkness and its edge does not crawl (D33). On a grid
/// fixed in the hall, a plane slid across the few texels of the coarse
/// levels that cover it, and the shadow of a high plane grew and shrank by
/// whole texels from frame to frame.
pub(super) fn plane_shadow_box(centre: DVec3, origin: DVec3, radius: f64) -> (DVec3, f64) {
    const SIZES_PER_DOUBLING: f64 = 8.0;
    let wanted = (radius * PLANE_SHADOW_MARGIN).max(1e-3);
    let step = 2.0_f64.powf(wanted.log2().floor()) / SIZES_PER_DOUBLING;
    let half_extent = (wanted / step).ceil() * step;
    let texel = 2.0 * half_extent / f64::from(PLANE_SHADOW_COARSEST);
    // The two directions across the light, as the map's view has them.
    let view = look_at_mat4(sun_direction(), DVec3::ZERO, DVec3::X);
    let across = [view.row(0).truncate(), view.row(1).truncate()];
    let from_origin = centre - origin;
    // From the nearest point of the grid: at most half a texel. The grid's
    // points lie half a texel off the origin, so a plane whose box is
    // centred on its origin has its middle on the middle of a texel of the
    // coarsest level, and darkens that texel at least.
    let off_grid: DVec3 =
        across.iter().map(|axis| axis * (from_origin.dot(*axis).rem_euclid(texel) - texel / 2.0)).sum();
    (centre - off_grid, half_extent)
}

/// One level of the plane's shadow map: 0 the finest, each with
/// [`PLANE_SHADOW_LEVEL_STEP`] times larger texels than the one before.
/// Always below [`PLANE_SHADOW_LEVELS`]: only [`PlaneShadowLevel::all`] and
/// [`PlaneShadowLevel::COARSEST`] make one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PlaneShadowLevel(u32);

impl PlaneShadowLevel {
    pub(super) const COARSEST: Self = PlaneShadowLevel(PLANE_SHADOW_LEVELS - 1);

    /// Every level, the finest first.
    pub(super) fn all() -> impl Iterator<Item = Self> {
        (0..PLANE_SHADOW_LEVELS).map(PlaneShadowLevel)
    }

    /// The side of the level's map, in texels.
    pub(super) const fn side(self) -> u32 {
        PLANE_SHADOW_SIZE / PLANE_SHADOW_LEVEL_STEP.pow(self.0)
    }

    /// The corner of the level's map in the atlas, in texels. The parts of
    /// the levels lie side by side from the left, at the row
    /// [`HALL_SHADOW_HEIGHT`]; each holds its map [`PLANE_SHADOW_PAD`]
    /// texels inside its edges. `light.wesl` has the same rule.
    pub(super) const fn corner(self) -> [u32; 2] {
        let mut left = 0;
        let mut before = 0;
        while before < self.0 {
            left += PlaneShadowLevel(before).side() + 2 * PLANE_SHADOW_PAD;
            before += 1;
        }
        [left + PLANE_SHADOW_PAD, HALL_SHADOW_HEIGHT + PLANE_SHADOW_PAD]
    }
}

/// The hall's shadow map: fixed, as only the fixed parts of the hall cast
/// into it, though the shadow pass draws it again each frame (D67).
#[derive(Debug, Clone, Copy)]
pub(super) struct HallShadow {
    /// World to the map's clip space.
    pub(super) view_proj: DMat4,
    /// The side of a texel on the floor, in metres.
    pub(super) texel: f64,
}

impl HallShadow {
    /// A box along the light that holds the whole hall, with texels that are
    /// square on the floor (D67).
    ///
    /// The map's picture plane is the floor, not a plane across the light:
    /// each point goes along the light down to the floor, and where it lands
    /// gives its place in the map. So a texel covers a square of floor, the
    /// shadows of the arches are as sharp along the hall as across it, and
    /// the hall's long side lies on the map's long side. The depth is the
    /// distance along the light, as in any shadow map.
    pub(super) fn new() -> Self {
        let sun = sun_direction();
        // To the floor's x and z where the light through a point lands, and
        // the point's height toward the light.
        let along_light = DMat4::from_cols(
            DVec4::new(1.0, 0.0, sun.x, 0.0),
            DVec4::new(-sun.x / sun.y, -sun.z / sun.y, sun.y, 0.0),
            DVec4::new(0.0, 1.0, sun.z, 0.0),
            DVec4::W,
        );
        let (low, high) =
            (DVec3::new(HALL.start, 0.0, -HALL.half_width), DVec3::new(HALL.end, HALL.ridge_height(), HALL.half_width));
        let corners = (0..8).map(|i| {
            let pick = |bit: usize, axis: usize| if i & bit == 0 { low[axis] } else { high[axis] };
            along_light.transform_point3(DVec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
        });
        let (min, max) =
            corners.fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        // One texel for both sides of the map: the larger one the two need.
        let texels = DVec2::new(f64::from(SHADOW_ATLAS_SIZE), f64::from(HALL_SHADOW_HEIGHT));
        let texel = ((max - min).truncate() / texels).max_element();
        let (middle, half) = ((min + max).truncate() / 2.0, texels * texel / 2.0);
        // As if looking down -Z: the depth runs from -max.z, nearest to the
        // light, to -min.z.
        let (from, to) = (middle - half, middle + half);
        let projection = directx::orthographic(from.x, to.x, from.y, to.y, -max.z, -min.z);
        HallShadow { view_proj: projection * along_light, texel }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `plane_level` in `light.wesl` finds a level's part of the atlas by a
    /// sum in closed form; it agrees with [`PlaneShadowLevel::corner`].
    #[test]
    fn the_shaders_find_each_level_where_it_is_drawn() {
        for (index, level) in PlaneShadowLevel::all().enumerate() {
            let (size, step, pad) = (level.side() as f32, PLANE_SHADOW_LEVEL_STEP as f32, PLANE_SHADOW_PAD as f32);
            let shrink = size / PLANE_SHADOW_SIZE as f32;
            let left = PLANE_SHADOW_SIZE as f32 * (1.0 - shrink) / (1.0 - 1.0 / step) + 2.0 * pad * index as f32;
            let corner = level.corner().map(|texels| texels as f32);
            assert_eq!([left + pad, HALL_SHADOW_HEIGHT as f32 + pad], corner, "level {index}");
        }
    }

    /// Where a world point falls in the hall's shadow map: texels from the
    /// map's corner, and the depth.
    fn in_hall_map(point: DVec3) -> DVec3 {
        let clip = HallShadow::new().view_proj.project_point3(point);
        let texels = DVec2::new(f64::from(SHADOW_ATLAS_SIZE), f64::from(HALL_SHADOW_HEIGHT));
        ((clip.truncate() * DVec2::new(0.5, -0.5) + 0.5) * texels).extend(clip.z)
    }

    /// A texel of the hall's map covers a square of floor no wider than
    /// 7 cm, the same along the hall and across it (D67), and the map holds
    /// every corner of the hall.
    #[test]
    fn the_hall_map_has_square_texels_on_the_floor() {
        let on_floor = DVec3::new(30.0, 0.0, 4.0);
        let texels_per_metre = |step: DVec3| (in_hall_map(on_floor + step) - in_hall_map(on_floor)).truncate().length();
        let (along, across) = (1.0 / texels_per_metre(DVec3::X), 1.0 / texels_per_metre(DVec3::Z));
        assert!((along - across).abs() < 1e-9 * along, "texels of {along:.4} m along and {across:.4} m across");
        assert!(along <= 0.07, "texels of {along:.4} m");
        assert!(
            (along - HallShadow::new().texel).abs() < 1e-9,
            "the frame tells the shaders {}",
            HallShadow::new().texel
        );
        let size = DVec2::new(f64::from(SHADOW_ATLAS_SIZE), f64::from(HALL_SHADOW_HEIGHT));
        for corner in 0..8 {
            let pick = |bit: usize, low: f64, high: f64| if corner & bit == 0 { low } else { high };
            let point = DVec3::new(
                pick(1, HALL.start, HALL.end),
                pick(2, 0.0, HALL.ridge_height()),
                pick(4, -HALL.half_width, HALL.half_width),
            );
            let at = in_hall_map(point);
            // The map is fitted to these corners: some lie on its border.
            let inside = at.truncate().cmpge(DVec2::splat(-1e-9)).all()
                && at.truncate().cmple(size + 1e-9).all()
                && (-1e-9..=1.0 + 1e-9).contains(&at.z);
            assert!(inside, "the corner {point} lies at {at} in the map");
        }
    }
}
