//! Opt-in maps-only movement smoke check; the original cache needs no definitions.
#[path = "support/selected_maps.rs"]
mod validation;

#[test]
#[ignore = "requires an explicit RS2009_SELECTED_MAPS maps-only reference directory"]
fn selected_maps_decode_and_movement_obeys_loaded_boundaries() {
    validation::validate_selected_maps(false);
}
