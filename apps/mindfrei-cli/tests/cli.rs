//! Die Kommandozeile als Ganzes: Dateien, die es schon gibt, und Ausgaben, die niemand liest.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("mindfrei-cli-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    /// Startet die Kommandozeile in diesem Ordner: gelungen, Ausgabe, Fehler.
    fn run(&self, args: &[&str], input: &str) -> (bool, String, String) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_mindfrei-cli"))
            .args(args)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn new_never_replaces_a_file_unasked() {
    let d = Dir::new("neu");
    assert!(d.run(&["new", "plan", "Erste"], "").0);
    // ohne Endung ist dieselbe Datei gemeint
    let (ok, _, err) = d.run(&["new", "plan", "Zweite"], "");
    assert!(!ok && err.contains("--force"), "{err}");
    assert!(d.run(&["show", "plan.mm"], "").1.contains("Erste"));
    let (ok, out, err) = d.run(&["new", "plan", "--force", "Zweite", "1"], "");
    assert!(ok && out.contains("plan.mm"), "{out}{err}");
    assert!(d.run(&["show", "plan.mm"], "").1.contains("Zweite"));
}

#[test]
fn a_batch_saves_where_it_was_told() {
    let d = Dir::new("stapel");
    std::fs::write(d.0.join("liste.md"), "# Liste\n\n- a\n").unwrap();
    let (ok, _, err) = d.run(&["batch", "liste.md"], "file.new {\"title\": \"Neu\"}\nfile.saveAs {\"path\": \"neu.mm\"}\nnode.addChild {\"path\": \"\", \"text\": \"danach\"}\n");
    assert!(ok, "{err}");
    assert!(d.run(&["show", "neu.mm"], "").1.contains("danach"));
    assert_eq!(std::fs::read_to_string(d.0.join("liste.md")).unwrap(), "# Liste\n\n- a\n");
}

/// `mindfrei-cli commands | head -1` endet ohne Fehler.
#[cfg(unix)]
#[test]
fn nobody_reads_the_output() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mindfrei-cli")).arg("commands").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(c.stdout.take());
    let o = c.wait_with_output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}
