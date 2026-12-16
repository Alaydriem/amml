use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::Environment::SetEnvironmentVariableW;

use crate::TempRedirectError;

/// Points the temp folder of this process at one folder, by setting `TMP` and `TEMP` in the process environment.
///
/// `GetTempPathW`, `GetTempPathA` and `GetTempPath2W` read these variables on every call, in every module, so the
/// game, its DLLs, the loader and the mods all get the folder. The folder is created when missing and never cleared.
pub struct TempRedirect {
    folder: PathBuf,
}

impl TempRedirect {
    /// The variables set, in the order Windows reads them.
    pub const VARIABLES: [&'static str; 2] = ["TMP", "TEMP"];

    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Creates the folder and sets both variables to its absolute path, which is returned. On an error the
    /// variables keep the values they had.
    pub fn install(&self) -> Result<PathBuf, TempRedirectError> {
        let folder_error = |source| TempRedirectError::Folder { path: self.folder.clone(), source };
        std::fs::create_dir_all(&self.folder).map_err(folder_error)?;
        let absolute = std::path::absolute(&self.folder).map_err(folder_error)?;
        let before: Vec<Option<OsString>> = Self::VARIABLES.iter().map(std::env::var_os).collect();
        for (index, name) in Self::VARIABLES.iter().enumerate() {
            if let Err(error) = Self::set(name, Some(absolute.as_os_str())) {
                for (done, old) in Self::VARIABLES.iter().zip(&before).take(index) {
                    // A failed restore leaves the new value, which still names a usable folder.
                    let _ = Self::set(done, old.as_deref());
                }
                return Err(error);
            }
        }
        Ok(absolute)
    }

    // Sets `name` to `value`, or removes it for `None`.
    fn set(name: &'static str, value: Option<&OsStr>) -> Result<(), TempRedirectError> {
        let wide = |text: &OsStr| text.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let name_wide = wide(OsStr::new(name));
        let value_wide = value.map(wide);
        let value_ptr = value_wide.as_ref().map_or(std::ptr::null(), |text| text.as_ptr());
        // SAFETY: both buffers are NUL-terminated UTF-16 that live until the call returns; a null value removes the
        // variable, as the API allows.
        let ok = unsafe { SetEnvironmentVariableW(name_wide.as_ptr(), value_ptr) };
        if ok == 0 {
            // SAFETY: `GetLastError` has no preconditions.
            let code = unsafe { GetLastError() };
            return Err(TempRedirectError::Variable { name, code });
        }
        Ok(())
    }
}
