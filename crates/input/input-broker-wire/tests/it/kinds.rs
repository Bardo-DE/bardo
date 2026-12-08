use input_broker_wire::{Kind, Maker};

#[test]
fn every_kind_round_trips_its_code_and_has_one_maker() {
    const WANT: &[(Kind, u8, Maker)] = &[
        (Kind::MouseGesturesTouchpad, 1, Maker::PadDaemon),
        (Kind::MouseGesturesWheel, 2, Maker::PadDaemon),
        (Kind::MouseGesturesKeys, 3, Maker::PadDaemon),
    ];
    assert_eq!(WANT.len(), Kind::ALL.len());
    for &(kind, code, maker) in WANT {
        assert_eq!(kind.code(), code, "{kind:?}");
        assert_eq!(Kind::from_code(code), Some(kind));
        assert_eq!(kind.maker(), maker, "{kind:?}");
    }
}

#[test]
fn unassigned_codes_are_no_kind() {
    let known: Vec<u8> = Kind::ALL.iter().map(|k| k.code()).collect();
    for code in 0..=u8::MAX {
        assert_eq!(
            Kind::from_code(code).is_some(),
            known.contains(&code),
            "{code}"
        );
    }
}
