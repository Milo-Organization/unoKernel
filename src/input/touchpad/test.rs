//! Tests for the touchpad.

use super::{Action, Contact, LEFT, RIGHT, Touchpad};

pub fn self_test() {
    use crate::util::sync::SpinLock;

    /// What happened, and then nothing.
    static SEEN: SpinLock<([Action; 8], usize)> = SpinLock::new((
        [Action {
            x: 0,
            y: 0,
            wheel: 0,
            buttons: 0,
        }; 8],
        0,
    ));
    let finger = |id, x: i32, y: i32| {
        Some(Contact {
            id,
            x: x * 100,
            y: y * 100,
            is_down: true,
            is_finger: true,
        })
    };
    let palm = |id, x, y| {
        finger(id, x, y).map(|contact| Contact {
            is_finger: false,
            ..contact
        })
    };
    let mut see = |action| {
        let mut seen = SEEN.lock();
        let count = seen.1;
        seen.0[count] = action;
        seen.1 += 1;
    };
    // Checks which buttons were down each time that something happened.
    let expect = |buttons: &[u8]| {
        let mut seen = SEEN.lock();
        let actions = &seen.0[..seen.1];
        assert!(
            actions
                .iter()
                .map(|action| action.buttons)
                .eq(buttons.iter().copied()),
            "{actions:?}"
        );
        seen.1 = 0;
        seen.0[..buttons.len()].iter().fold((0, 0, 0), |sum, a| {
            (sum.0 + a.x, sum.1 + a.y, sum.2 + a.wheel)
        })
    };
    let new = || Touchpad::new((100_000, 60_000), 2200);

    // A tap, and then two of them. Both are pressed, and end by themselves.
    let mut pad = new();
    pad.update(&[finger(1, 500, 300)], false, 1000, &mut see);
    pad.update(&[finger(1, 503, 300)], false, 1050, &mut see);
    expect(&[]);
    pad.update(&[], false, 1100, &mut see);
    expect(&[LEFT]);
    pad.update(&[finger(1, 500, 300)], false, 1200, &mut see);
    pad.update(&[], false, 1250, &mut see);
    expect(&[0, LEFT]);
    pad.let_go(1300, &mut see);
    expect(&[]);
    assert!(!pad.is_idle());
    pad.let_go(1500, &mut see);
    expect(&[0]);
    assert!(pad.is_idle());

    // A finger that comes back drags until it is gone.
    pad.update(&[finger(1, 500, 300)], false, 2000, &mut see);
    pad.update(&[], false, 2050, &mut see);
    pad.update(&[finger(2, 500, 300)], false, 2100, &mut see);
    pad.update(&[finger(2, 510, 300)], false, 2110, &mut see);
    pad.update(&[finger(2, 540, 300)], false, 2120, &mut see);
    let (x, y, _) = expect(&[LEFT, LEFT]);
    assert!(x > 30 && y == 0);
    pad.update(&[finger(2, 540, 300)], false, 3000, &mut see);
    expect(&[]);
    pad.update(&[], false, 3010, &mut see);
    expect(&[0]);
    // The same if it turns out to be a palm.
    pad.update(&[finger(1, 500, 300)], false, 4000, &mut see);
    pad.update(&[], false, 4050, &mut see);
    pad.update(&[finger(2, 500, 300)], false, 4100, &mut see);
    pad.update(&[palm(2, 500, 300)], false, 4110, &mut see);
    pad.update(&[], false, 4120, &mut see);
    expect(&[LEFT, 0]);

    // Slow moves are exact, and nothing gets lost: 11 millimeters are 110 pixels,
    // but the first one only shows that it moves.
    let mut pad = new();
    for step in 0..=110 {
        let time = 1000 + step as u64 * 50;
        pad.update(&[finger(1, 100 + step, 300)], false, time, &mut |action| {
            assert!(action.x <= 1 && action.y == 0 && action.buttons == 0);
            if action.x == 1 && step == 110 {
                see(action);
            }
        });
    }
    expect(&[0]);
    // The same way in one tenth of the time goes further.
    let mut pad = new();
    pad.update(&[finger(1, 100, 300)], false, 1000, &mut see);
    pad.update(&[finger(1, 110, 300)], false, 1010, &mut see);
    pad.update(&[finger(1, 140, 300)], false, 1020, &mut see);
    let (x, _, _) = expect(&[0]);
    assert!((80..=90).contains(&x), "{x}");
    // That was not a tap.
    pad.update(&[], false, 1030, &mut see);
    expect(&[]);

    // Two fingers scroll. The one that is left does not move the pointer, unless
    // it stays.
    let mut pad = new();
    let two = |y| [finger(1, 400, y), finger(2, 600, y)];
    pad.update(&two(300), false, 1000, &mut see);
    pad.update(&two(310), false, 1010, &mut see);
    pad.update(&two(360), false, 1020, &mut see);
    assert_eq!(expect(&[0]), (0, 0, 1));
    pad.update(&two(270), false, 1030, &mut see);
    assert_eq!(expect(&[0]), (0, 0, -2));
    pad.update(&[finger(2, 610, 270)], false, 1040, &mut see);
    expect(&[]);
    pad.update(&[finger(2, 640, 270)], false, 1300, &mut see);
    expect(&[0]);
    pad.update(&[], false, 1310, &mut see);
    expect(&[]);
    // Without moving, that is a right click.
    pad.update(&two(300), false, 2000, &mut see);
    pad.update(&[finger(2, 600, 300)], false, 2050, &mut see);
    pad.update(&[], false, 2060, &mut see);
    expect(&[RIGHT, 0]);

    // The real button: left, right in the corner, and right with two fingers. It
    // is not a tap when it ends.
    let mut pad = new();
    for (contacts, expected) in [
        ([finger(1, 300, 300), None], LEFT),
        ([finger(1, 900, 580), None], RIGHT),
        (two(300), RIGHT),
    ] {
        pad.update(&contacts, false, 1000, &mut see);
        pad.update(&contacts, true, 1010, &mut see);
        pad.update(&contacts, false, 1020, &mut see);
        pad.update(&[], false, 1030, &mut see);
        expect(&[expected, 0]);
    }
    // One finger holds it, and another one moves.
    pad.update(&[finger(1, 300, 500)], true, 2000, &mut see);
    let second = |x| [finger(1, 300, 500), finger(2, x, 300)];
    pad.update(&second(500), true, 2010, &mut see);
    pad.update(&second(510), true, 2020, &mut see);
    pad.update(&second(540), true, 2030, &mut see);
    let (x, _, _) = expect(&[LEFT, LEFT]);
    assert!(x > 30);
    pad.update(&[], false, 2040, &mut see);
    expect(&[0]);

    // Right after a key, a short touch is not a tap, and has to go further before
    // the pointer moves. The real button works.
    let mut pad = new();
    pad.typed = Some(1000);
    pad.update(&[finger(1, 500, 300)], false, 1400, &mut see);
    pad.update(&[finger(1, 515, 300)], false, 1410, &mut see);
    pad.update(&[finger(1, 520, 300)], false, 1420, &mut see);
    pad.update(&[], false, 1430, &mut see);
    expect(&[]);
    pad.update(&[finger(1, 500, 300)], true, 1440, &mut see);
    pad.update(&[], false, 1450, &mut see);
    expect(&[LEFT, 0]);
    pad.update(&[finger(1, 500, 300)], false, 1460, &mut see);
    pad.update(&[finger(1, 530, 300)], false, 1470, &mut see);
    pad.update(&[finger(1, 560, 300)], false, 1480, &mut see);
    let (x, _, _) = expect(&[0]);
    assert!(x > 30);
    pad.update(&[], false, 1490, &mut see);
    // The same if the key comes during the touch, but not a while later.
    pad.update(&[finger(1, 500, 300)], false, 2000, &mut see);
    pad.typed = Some(2050);
    pad.update(&[], false, 2100, &mut see);
    expect(&[]);
    pad.update(&[finger(1, 500, 300)], false, 2600, &mut see);
    pad.update(&[], false, 2650, &mut see);
    expect(&[LEFT]);
    pad.let_go(3000, &mut see);
    expect(&[0]);

    // A palm does nothing at all, even if it looks like a finger at first.
    pad.update(&[finger(1, 100, 100)], false, 5000, &mut see);
    pad.update(&[palm(1, 100, 100)], false, 5010, &mut see);
    pad.update(&[finger(1, 200, 100)], false, 5020, &mut see);
    pad.update(&[], false, 5030, &mut see);
    expect(&[]);
    assert!(pad.is_idle());
}
