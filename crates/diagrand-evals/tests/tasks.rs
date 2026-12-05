//! Every task can be done, and none is done before it is begun.

use diagrand_evals::{Fonts, tasks};

fn folder(task: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("evals-{task}"))
}

#[test]
fn there_are_tasks_of_each_kind() {
    let all = tasks().unwrap();
    assert!(all.len() >= 10, "{} tasks", all.len());
    // Some begin with nothing and some with a document.
    let from_nothing = all
        .iter()
        .filter(|task| !task.prepare(&folder(&task.name)).unwrap().is_file())
        .count();
    assert!(from_nothing >= 3 && all.len() - from_nothing >= 5);
    for task in &all {
        assert!(task.prompt.contains("diagram.graffle"), "{}", task.name);
    }
}

#[test]
fn every_task_can_be_done_and_none_is_done_before_it_is_begun() {
    for task in tasks().unwrap() {
        let folder = folder(&format!("{}-solved", task.name));
        let file = task.prepare(&folder).unwrap();

        // As it starts, the task is not done; and the same folder made
        // again is the same document.
        let before = task.score(&file, Fonts::Any);
        assert!(
            !before.passed(),
            "{} is done before it is begun:\n{}",
            task.name,
            before.text()
        );
        // No line of the expectations is one the scorer cannot read.
        for finding in &before.findings {
            assert!(
                !finding.found.contains("cannot be read")
                    && !finding.found.contains("not something that can be asked")
                    && !finding.found.starts_with("error:"),
                "{}: {}\n{}",
                task.name,
                finding.expected,
                finding.found
            );
        }

        // Done as its own solution does it, everything asked for holds.
        // The solutions are not in the repository: where they are not at
        // hand, that much is not tried, as with OmniGraffle's own
        // documents where it is not installed.
        if !task.has_solution() {
            eprintln!("skipped: {} has no solution here", task.name);
            continue;
        }
        task.solve(&file).unwrap_or_else(|why| panic!("{why}"));
        let after = task.score(&file, Fonts::Any);
        assert!(
            after.passed(),
            "{} is not done by its own solution:\n{}",
            task.name,
            after.text()
        );
        // And every expectation is worth something: no task is all of
        // things that were true to begin with. (One that begins with no
        // document fails as a whole before it is begun.)
        if file.is_file() && before.findings.len() > 1 {
            let news = before
                .findings
                .iter()
                .zip(&after.findings)
                .filter(|(before, after)| !before.passed && after.passed)
                .count();
            assert!(news >= 1, "{}", task.name);
        }
    }
}

#[test]
fn half_a_solution_is_not_a_solution() {
    // Each solution less its last command leaves something undone.
    for task in tasks().unwrap() {
        if !task.has_solution() {
            eprintln!("skipped: {} has no solution here", task.name);
            continue;
        }
        let folder = folder(&format!("{}-half", task.name));
        let file = task.prepare(&folder).unwrap();
        let text = std::fs::read_to_string(
            diagrand_evals::tasks_folder()
                .join(&task.name)
                .join("solution.txt"),
        )
        .unwrap();
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let most = lines[..lines.len() - 1].join("\n");
        task.carry_out_for_test(&most, &file).unwrap();
        let report = task.score(&file, Fonts::Any);
        assert!(
            !report.passed(),
            "{} is done without the last step of its solution:\n{}",
            task.name,
            report.text()
        );
    }
}
