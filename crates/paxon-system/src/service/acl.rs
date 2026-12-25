//! Who may change a file or folder on Windows: the system service runs its program as
//! LocalService (and the update helper as LocalSystem), so neither the program nor its folder
//! nor the service's data folder may be writable by anyone but the system and the
//! administrators (CC-10, CC-11).

use std::ffi::c_void;
use std::path::Path;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce, INHERIT_ONLY_ACE,
    OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
};

/// The system.
pub const SYSTEM: &str = "S-1-5-18";
/// The administrators.
pub const ADMINISTRATORS: &str = "S-1-5-32-544";
/// TrustedInstaller (owns the system's folders).
pub const TRUSTED_INSTALLER: &str =
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
/// LocalService, the account of the core's service.
pub const LOCAL_SERVICE: &str = "S-1-5-19";

/// The rights that change a file or a folder (its data, its entries, its rights, itself).
const WRITE: u32 = 0x0002 // write data, add a file
    | 0x0004 // append, add a folder
    | 0x0040 // delete an entry
    | 0x0001_0000 // delete
    | 0x0004_0000 // change the rights
    | 0x0008_0000 // take the ownership
    | 0x1000_0000 // all
    | 0x4000_0000; // write

/// The owner of `path` and who else may change it, as SIDs.
pub struct Rights {
    pub owner: String,
    /// The SIDs of the entries that allow changing it (not those only inherited by what is
    /// made inside); `None` in the list: no rights at all (everyone may do everything).
    pub writers: Vec<Option<String>>,
}

fn wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain([0]).collect()
}

fn sid_text(sid: PSID) -> Option<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: a SID of a live security descriptor; the text is freed below
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 || text.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string of the system
    let len = (0..).take_while(|&i| unsafe { *text.add(i) } != 0).count();
    // SAFETY: `len` characters of it
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) });
    // SAFETY: allocated by the system with LocalAlloc
    unsafe { LocalFree(text.cast()) };
    Some(s)
}

/// The owner and the writers of `path`.
pub fn rights(path: &Path) -> Result<Rights, String> {
    let name = wide(path);
    let mut owner: PSID = std::ptr::null_mut();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: a NUL-terminated path and pointers to live variables
    let e = unsafe {
        GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            &mut dacl,
            std::ptr::null_mut(),
            &mut sd,
        )
    };
    if e != ERROR_SUCCESS {
        return Err(format!("{}: {}", path.display(), std::io::Error::from_raw_os_error(e as i32)));
    }
    let owner = sid_text(owner).unwrap_or_default();
    let mut writers = Vec::new();
    if dacl.is_null() {
        writers.push(None);
    } else {
        // SAFETY: the DACL of the descriptor, alive until it is freed
        let count = unsafe { (*dacl).AceCount };
        for i in 0..u32::from(count) {
            let mut ace: *mut c_void = std::ptr::null_mut();
            // SAFETY: an index below the count
            if unsafe { GetAce(dacl, i, &mut ace) } == 0 {
                continue;
            }
            // SAFETY: every ACE begins with its header
            let header = unsafe { *(ace as *const ACE_HEADER) };
            // allowing entries only (0), not those inherited by what is made inside alone
            if header.AceType != 0 || u32::from(header.AceFlags) & INHERIT_ONLY_ACE != 0 {
                continue;
            }
            let allowed = ace as *const ACCESS_ALLOWED_ACE;
            // SAFETY: an ACCESS_ALLOWED_ACE (type 0); its SID begins at SidStart
            let (mask, sid) =
                unsafe { ((*allowed).Mask, std::ptr::addr_of!((*allowed).SidStart) as PSID) };
            if mask & WRITE != 0 {
                writers.push(sid_text(sid));
            }
        }
    }
    // SAFETY: allocated by GetNamedSecurityInfoW with LocalAlloc
    unsafe { LocalFree(sd) };
    Ok(Rights { owner, writers })
}

/// Fails unless `path` belongs to the system or the administrators and only they (and
/// `also`) may change it.
pub fn only_admins_write(path: &Path, also: &[&str]) -> Result<(), String> {
    let r = rights(path)?;
    let trusted = |sid: &str| [SYSTEM, ADMINISTRATORS, TRUSTED_INSTALLER].contains(&sid);
    if !trusted(&r.owner) {
        return Err(format!(
            "{} belongs to {}, not to the administrators",
            path.display(),
            r.owner
        ));
    }
    for w in &r.writers {
        match w {
            Some(sid) if trusted(sid) || also.contains(&sid.as_str()) => {}
            Some(sid) => {
                return Err(format!("{} may be changed by {sid}", path.display()));
            }
            None => return Err(format!("{} may be changed by everyone", path.display())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's folder belongs to TrustedInstaller and only the system and the
    /// administrators may change it; a temporary folder of the user may be changed by them.
    #[test]
    fn rights_are_read() {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let system32 = Path::new(&root).join("System32");
        assert!(only_admins_write(&system32, &[]).is_ok(), "{:?}", rights(&system32).err());
        let dir = tempfile::tempdir().unwrap();
        assert!(only_admins_write(dir.path(), &[]).is_err());
    }
}
