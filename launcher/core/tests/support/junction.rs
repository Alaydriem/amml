use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

// Directory junctions made with `mklink /J`, which needs no admin rights.
pub struct Junction;

impl Junction {
    pub fn make(link: &Path, target: &Path) {
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        // `cmd` reads a `/` inside a path as a switch and splits an unquoted path at `=`
        let native = |path: &Path| format!("\"{}\"", path.to_string_lossy().replace('/', "\\"));
        let status = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .raw_arg(native(link))
            .raw_arg(native(target))
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J {} {}", link.display(), target.display());
    }
}
