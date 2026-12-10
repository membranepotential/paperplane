//! Export of the crease pattern as a FOLD file, version 1.2
//! (<https://edemaine.github.io/fold/doc/spec.html>), so a plane can be opened
//! in Origami Simulator: [`Packet::to_fold_json`].

use serde_json::json;

use crate::Packet;
use crate::crease_pattern::{Assignment, CreasePattern};

impl Packet {
    /// The crease pattern as a FOLD file (JSON), for Origami Simulator and
    /// other tools.
    pub fn to_fold_json(&self) -> String {
        to_json(&CreasePattern::of(self))
    }
}

fn to_json(pattern: &CreasePattern) -> String {
    let (letters, angles): (Vec<&str>, Vec<f64>) = pattern
        .edges
        .iter()
        .map(|edge| match edge.assignment {
            Assignment::Boundary => ("B", 0.0),
            // FOLD counts valley folds positive and mountain folds negative.
            Assignment::Mountain => ("M", -180.0),
            Assignment::Valley => ("V", 180.0),
            Assignment::Flat => ("F", 0.0),
        })
        .unzip();
    let file = json!({
        "file_spec": 1.2,
        "file_creator": "paperplane",
        "file_classes": ["singleModel"],
        "frame_classes": ["creasePattern"],
        "frame_attributes": ["2D"],
        "frame_unit": "m",
        "vertices_coords": pattern.vertices.iter().map(|v| [v.x, v.y]).collect::<Vec<_>>(),
        "edges_vertices": pattern.edges.iter().map(|e| [e.from, e.to]).collect::<Vec<_>>(),
        "edges_assignment": letters,
        "edges_foldAngle": angles,
        "faces_vertices": pattern.faces,
    });
    // The alternate form of a JSON value prints it on several lines.
    format!("{file:#}")
}
