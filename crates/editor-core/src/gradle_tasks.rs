//! B6: the Gradle tasks of a service (`gradlew :module:tasks --all`), read once and kept in the data folder until a build file
//! changes, so the panel opens at once the next time. Running a task goes through `run.rs` like Run and Test do.
use crate::contract::GradleTask;

/// Reads the output of `gradle tasks --all --console=plain`: a line followed by a line of dashes starts a group (`Build tasks`),
/// each task is `name - description` or only `name`. The `Rules` group and Gradle's own hints are left out.
pub fn parse(output: &str) -> Vec<GradleTask> {
    let lines: Vec<&str> = output.lines().collect();
    let mut group = String::new();
    let mut skip = true;
    let mut out: Vec<GradleTask> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i].trim_end();
        let next_is_rule = lines.get(i + 1).map(|n| n.trim().len() > 2 && n.trim().chars().all(|c| c == '-')).unwrap_or(false);
        if next_is_rule && !l.trim().is_empty() && !l.trim().chars().all(|c| c == '-') {
            let g = l.trim();
            skip = !g.ends_with("tasks") || g.starts_with("Tasks runnable");
            group = g.trim_end_matches(" tasks").to_string();
            i += 2;
            continue;
        }
        if !skip && !l.is_empty() && !l.starts_with('>') && !l.starts_with("To see") && !l.starts_with("BUILD") {
            let (name, desc) = match l.split_once(" - ") {
                Some((n, d)) => (n.trim(), d.trim()),
                None => (l.trim(), ""),
            };
            if !name.is_empty()
                && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ':' | '.' | '-' | '_'))
                && !out.iter().any(|t| t.name == name)
            {
                out.push(GradleTask {
                    name: name.to_string(),
                    group: group.clone(),
                    description: desc.trim_end_matches(" [more]").to_string(),
                });
            }
        }
        i += 1;
    }
    out
}

/// A cheap fingerprint of the build files of a Gradle folder (size + modified time of `build.gradle(.kts)`, `settings.gradle(.kts)`,
/// `gradle.properties`): the cache is used while it stays the same.
pub fn fingerprint(dirs: &[&std::path::Path]) -> String {
    let mut parts = vec![];
    for d in dirs {
        for n in ["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts", "gradle.properties"] {
            if let Ok(m) = std::fs::metadata(d.join(n)) {
                let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                parts.push(format!("{n}:{}:{t}", m.len()));
            }
        }
    }
    parts.join("|")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_groups_names_and_descriptions() {
        let out = "> Task :tasks\n\n------------------------------------------------------------\nTasks runnable from project ':order'\n------------------------------------------------------------\n\nApplication tasks\n-----------------\nbootRun - Runs this project as a Spring Boot application.\n\nBuild tasks\n-----------\nassemble - Assembles the outputs of this project.\nbootJar - Assembles an executable jar archive.\n\nOther tasks\n-----------\ncompileJava - Compiles main Java source. [more]\nprocessResources\n\nRules\n-----\nPattern: clean<TaskName>: Cleans the output files of a task.\n\nTo see all tasks and more detail, run gradlew tasks --all\n\nBUILD SUCCESSFUL in 1s\n";
        let t = parse(out);
        let got: Vec<_> = t.iter().map(|x| format!("{}/{}/{}", x.group, x.name, x.description)).collect();
        assert_eq!(
            got,
            vec![
                "Application/bootRun/Runs this project as a Spring Boot application.",
                "Build/assemble/Assembles the outputs of this project.",
                "Build/bootJar/Assembles an executable jar archive.",
                "Other/compileJava/Compiles main Java source.",
                "Other/processResources/",
            ]
        );
    }

    #[test]
    fn fingerprint_changes_with_a_build_file() {
        let d = std::env::temp_dir().join(format!("hana-editor-gt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("build.gradle"), "a").unwrap();
        let a = fingerprint(&[&d]);
        std::fs::write(d.join("build.gradle"), "ab").unwrap();
        assert_ne!(a, fingerprint(&[&d]));
        let _ = std::fs::remove_dir_all(&d);
    }
}
