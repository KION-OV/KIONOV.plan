fn open_dir(p: &std::path::Path) {
    let _ = std::process::Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .arg(p)
    .spawn();
}
