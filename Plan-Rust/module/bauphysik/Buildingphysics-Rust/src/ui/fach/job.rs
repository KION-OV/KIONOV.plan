pub(super) type Job<T> = JoinHandle<Result<T, String>>;
pub(super) fn work<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<Job<T>, String> {
    std::thread::Builder::new()
        .name("klimahaus-137".into())
        .stack_size(96 * 1024 * 1024)
        .spawn(move || f().map_err(|e| format!("{e:#}")))
        .map_err(|e| e.to_string())
}
pub(super) fn poll<T>(ui: &Ui, job: &mut Option<Job<T>>) -> Option<Result<T, String>> {
    if !job.as_ref()?.is_finished() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
        return None;
    }
    Some(
        job.take()?
            .join()
            .unwrap_or_else(|_| Err("Rechenfehler / Errore di calcolo".into())),
    )
}
