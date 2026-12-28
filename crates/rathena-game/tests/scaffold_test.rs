//! Integration test for rathena-game scaffold.
//! Ensures the crate is picked up by the workspace pipeline.

use rathena_game::placeholder;

#[test]
fn scaffold_placeholder_works() {
    assert_eq!(placeholder(), "rathena-game scaffold");
}
