//! Explorer selects the file it is told to reveal.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, process};

/// Waits until a window of Explorer has `EXPECTED_PATH` selected, and closes
/// it. Otherwise prints what the open windows have selected, and fails.
const WAIT_FOR_SELECTION: &str = r#"
$shell = New-Object -ComObject Shell.Application
function Get-Selection($window) { @($window.Document.SelectedItems() | ForEach-Object { $_.Path }) }
$deadline = (Get-Date).AddSeconds(90)
while ((Get-Date) -lt $deadline) {
    foreach ($window in @($shell.Windows())) {
        if ((Get-Selection $window) -contains $env:EXPECTED_PATH) { $window.Quit(); exit 0 }
    }
    Start-Sleep -Milliseconds 200
}
foreach ($window in @($shell.Windows())) { "$($window.LocationURL) has: $(Get-Selection $window)" }
exit 1
"#;

/// A new file in a directory whose name has a space.
fn create_file() -> PathBuf {
    let directory = env::temp_dir().join(format!("reveal this {}", process::id()));
    fs::create_dir_all(&directory).unwrap();
    // Explorer names files by their long names, which the variable for the
    // temporary directory may not.
    let directory = directory.canonicalize().unwrap();
    let directory = directory.to_str().unwrap().trim_start_matches(r"\\?\");
    // A second file that sorts first, so that selecting the wrong one shows.
    fs::write(Path::new(directory).join("another file.txt"), "text").unwrap();
    let path = Path::new(directory).join("the file.txt");
    fs::write(&path, "text").unwrap();
    path
}

#[test]
fn explorer_selects_the_revealed_file() {
    let path = create_file();
    // Explorer reports a failure after it did what it was asked.
    Command::new("explorer.exe")
        .arg(format!("/select,{}", path.display()))
        .status()
        .unwrap();
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            WAIT_FOR_SELECTION,
        ])
        .env("EXPECTED_PATH", &path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    // Explorer may still hold the directory, which is no failure of the proof.
    let _ = fs::remove_dir_all(path.parent().unwrap());
}
