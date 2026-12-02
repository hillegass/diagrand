//! `diagrand-evals`: lists the evaluation tasks, sets one up, and scores
//! what came of one. It does not run Claude: `evals/README.md` says how a
//! run is made.

use std::path::Path;
use std::process::ExitCode;

use diagrand_evals::{DOCUMENT, Fonts, Task, preamble, tasks};

const USAGE: &str = "usage:
  diagrand-evals list                   the tasks
  diagrand-evals prompt TASK            the words Claude is given, with what every task begins with
  diagrand-evals prepare TASK FOLDER    make the folder the task is done in
  diagrand-evals score TASK FOLDER      say whether what is in the folder does the task
  diagrand-evals solve TASK FOLDER      do the task as its own solution does (to try the scoring)";

fn run(arguments: &[String]) -> Result<bool, String> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["list"] => {
            for task in tasks()? {
                let first = task.prompt.lines().next().unwrap_or_default();
                println!("{:<18} {first}", task.name);
            }
            Ok(true)
        }
        ["prompt", task] => {
            // What every task begins with, and then the task.
            print!("{}{}", preamble()?, Task::named(task)?.prompt);
            Ok(true)
        }
        ["prepare", task, folder] => {
            let file = Task::named(task)?.prepare(Path::new(folder))?;
            if file.is_file() {
                println!("{} is ready in {folder}", DOCUMENT);
            } else {
                println!("{folder} is ready; the task begins with no document");
            }
            Ok(true)
        }
        ["solve", task, folder] => {
            let task = Task::named(task)?;
            task.solve(&Path::new(folder).join(DOCUMENT))?;
            println!("done as the solution does it");
            Ok(true)
        }
        ["score", task, folder] => {
            let report = Task::named(task)?.score(&Path::new(folder).join(DOCUMENT), Fonts::Here);
            print!("{}", report.text());
            Ok(report.passed())
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(true) => ExitCode::SUCCESS,
        // The task was not done: not a fault of the command.
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
