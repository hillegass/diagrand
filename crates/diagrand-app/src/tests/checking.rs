//! The panel of what is found wrong on the canvas: Arrange ▸ Check Diagram.

use super::*;

/// The findings the panel shows now.
fn shown(bench: &Bench) -> Vec<(&'static str, Vec<i64>)> {
    bench
        .front()
        .checking
        .as_ref()
        .map(|checking| {
            checking
                .findings
                .iter()
                .map(|finding| (finding.check, finding.graphics.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the panel shows a finding of a check about a graphic alone.
fn about(bench: &Bench, check: &str, graphic: i64) -> bool {
    shown(bench)
        .iter()
        .any(|(name, graphics)| *name == check && *graphics == [graphic])
}

/// Where a finding of a check about a graphic is in the panel's list.
fn place_of(bench: &Bench, check: &str, graphic: i64) -> usize {
    shown(bench)
        .iter()
        .position(|(name, graphics)| *name == check && *graphics == [graphic])
        .unwrap_or_else(|| panic!("no {check} about #{graphic}: {:?}", shown(bench)))
}

/// What is found wrong is shown only when asked for, in a panel beside the
/// canvas; each finding names what it is about, and is shown, put right or
/// dismissed from there; a dismissed one stays so after later changes,
/// while the program runs (the owner's design, 4 December 2026).
#[test]
fn what_is_wrong_is_found_shown_fixed_and_dismissed_from_a_panel() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "checking");
    assert!(bench.front().checking.is_none(), "not until asked");
    assert!(enabled(&bench, Command::Checks(CheckDo::Toggle)));
    bench.run(Command::Checks(CheckDo::Toggle));
    bench.work();
    let before = shown(&bench);
    // #2 moved off the canvas, past its left edge: found, with the move
    // that brings it back.
    bench.front_mut().change(&Change::Move {
        canvas: 0,
        graphics: vec![2],
        by: kurbo::Vec2::new(-400.0, 0.0),
    });
    bench.work();
    let off = place_of(&bench, "off-canvas", 2);
    let words = {
        let checking = bench.front().checking.as_ref().unwrap();
        let open = bench.front().open.as_ref().unwrap();
        crate::view::finding_words(&checking.findings[off], &open.loaded.document.canvases[0])
    };
    assert!(words.contains('“') && !words.contains("#2"), "{words}");
    painted(&mut bench, "checks-panel");
    // Shown: it is selected.
    bench.run(Command::Checks(CheckDo::Show(off)));
    assert_eq!(bench.front().open.as_ref().unwrap().selection, [2]);
    // Fixed: one step, and it is found no more.
    bench.run(Command::Checks(CheckDo::Fix(off)));
    bench.work();
    assert!(!about(&bench, "off-canvas", 2), "{:?}", shown(&bench));
    bench.run(Command::Undo);
    bench.work();
    let off = place_of(&bench, "off-canvas", 2);
    // Dismissed: gone, and not back after another change.
    bench.run(Command::Checks(CheckDo::Dismiss(off)));
    assert!(!about(&bench, "off-canvas", 2), "{:?}", shown(&bench));
    bench.front_mut().change(&Change::Move {
        canvas: 0,
        graphics: vec![3],
        by: kurbo::Vec2::new(1.0, 0.0),
    });
    bench.work();
    assert!(!about(&bench, "off-canvas", 2), "{:?}", shown(&bench));
    // Closed, and opened again: still dismissed.
    bench.run(Command::Checks(CheckDo::Toggle));
    assert!(bench.front().checking.is_none());
    bench.run(Command::Checks(CheckDo::Toggle));
    bench.work();
    assert!(!about(&bench, "off-canvas", 2), "{:?}", shown(&bench));
    let _ = before;
}
