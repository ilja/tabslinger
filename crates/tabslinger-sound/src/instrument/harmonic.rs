//! Where and when a finger or thumb touches the string for a harmonic.

use super::voicing as v;
use crate::events::Harmonic;

/// The node a touching finger settles on: the simplest fraction close to `node`.
pub(super) fn snapped_node(node: f64) -> f64 {
    (2..=v::HIGHEST_NODE_PARTIAL)
        .map(|partial| (node * f64::from(partial)).round() / f64::from(partial))
        .find(|fraction| {
            (0.0..1.0).contains(fraction)
                && *fraction > 0.0
                && (fraction - node).abs() <= v::NODE_TOLERANCE
        })
        .unwrap_or(node)
}

/// The node and firmness of the touch, `since` seconds after the string was let go, on a string
/// of `frequency` hertz.
pub(super) fn touch(harmonic: Option<Harmonic>, since: f64, frequency: f64) -> (f64, f64) {
    match harmonic {
        Some(Harmonic::Touched { node }) => (node, 1.0),
        Some(Harmonic::Pinch) if since >= v::PINCH_DELAY => (v::PINCH_NODE, 1.0),
        Some(Harmonic::Semi) if (v::PINCH_DELAY..semi_lift(frequency)).contains(&since) => {
            (v::PINCH_NODE, v::SEMI_TOUCH)
        }
        _ => (0.5, 0.0),
    }
}

fn semi_lift(frequency: f64) -> f64 {
    v::PINCH_DELAY + v::SEMI_PERIODS / frequency
}

#[cfg(test)]
mod tests {
    use super::snapped_node;

    #[test]
    fn a_node_near_a_fret_snaps_to_the_partial_it_sounds() {
        // Frets 12, 7, 5 and 4 as shares of the string from the bridge.
        for (fret, node) in [(12, 0.5), (7, 2.0 / 3.0), (5, 0.75), (4, 0.8)] {
            let at_fret = 2f64.powf(-f64::from(fret) / 12.0);
            assert_eq!(snapped_node(at_fret), node, "fret {fret}");
        }
    }
}
