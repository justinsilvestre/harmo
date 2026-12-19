use harmo::memory::kind::*;

#[test]
fn a_kind_parameter_can_be_overridden_by_its_key() {
    let mut params = MemoryParams::default();
    params.set("memory.bass.leap", 8.0);
    assert_eq!(params.of(&harmo::memory::bass::BASS_HELD)[0], 8.0);
}

#[test]
fn a_key_that_names_no_parameter_is_refused() {
    assert!(!MemoryParams::default().set("memory.bass.nothing", 8.0));
}
