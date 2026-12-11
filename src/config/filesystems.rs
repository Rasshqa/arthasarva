use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::config::{self, Env};

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    let upload_path: String = env
        .get("UPLOAD_STORAGE_PATH")
        .unwrap_or_else(|| "storage/app/uploads".to_owned());

    filesystems.add_disk("uploads", LocalDisk::new(upload_path));

    filesystems
}
