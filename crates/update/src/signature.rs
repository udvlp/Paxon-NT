//! The Authenticode signature of a Windows installer (K-5): checked by Windows
//! (`WinVerifyTrust`) and its publisher compared with that of the running program, before the
//! installer runs with administrator rights or as LocalSystem. `SHA256SUMS.txt` only tells a
//! damaged download; the signature tells who made it.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::Cryptography::{
    CERT_NAME_RDN_TYPE, CERT_X500_NAME_STR, CertGetNameStringW,
};
use windows_sys::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
    WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain,
    WTHelperProvDataFromStateData, WinVerifyTrust,
};

/// `TRUST_E_NOSIGNATURE`: the file carries no signature.
const NO_SIGNATURE: i32 = 0x800B0100_u32 as i32;

/// The publisher (the subject of the signing certificate) of `file` if Windows trusts its
/// embedded signature; None if it has none. A signature that is there and not trusted (a
/// changed file, an unknown or revoked certificate) is an error.
pub fn signer(file: &Path) -> Result<Option<String>, String> {
    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: path.as_ptr(),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        // (no waiting for the network: the certificate's chain is checked, its revocation not)
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    data.Anonymous.pFile = &mut info;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `data` and what it points at live through both calls; the state that the first
    // call opens is closed by the second.
    unsafe {
        let result = WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast());
        let subject = (result == 0).then(|| subject(data.hWVTStateData));
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast());
        match result {
            0 => subject.flatten().map(Some).ok_or_else(|| "no signer".to_string()),
            NO_SIGNATURE => Ok(None),
            e => Err(format!("the signature is not valid ({:#010x})", e as u32)),
        }
    }
}

/// The subject of the first signer's certificate in a verified state.
///
/// # Safety
/// `state` is the open state of a successful `WinVerifyTrust`.
unsafe fn subject(state: HANDLE) -> Option<String> {
    // SAFETY: the pointers come from the open state and are checked for null.
    unsafe {
        let provider = WTHelperProvDataFromStateData(state);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, 0, 0);
        if signer.is_null() || (*signer).csCertChain == 0 || (*signer).pasCertChain.is_null() {
            return None;
        }
        let cert = (*(*signer).pasCertChain).pCert;
        if cert.is_null() {
            return None;
        }
        let kind = CERT_X500_NAME_STR;
        let para = (&raw const kind).cast();
        let len = CertGetNameStringW(cert, CERT_NAME_RDN_TYPE, 0, para, std::ptr::null_mut(), 0);
        if len <= 1 {
            return None;
        }
        let mut name = vec![0u16; len as usize];
        CertGetNameStringW(cert, CERT_NAME_RDN_TYPE, 0, para, name.as_mut_ptr(), len);
        Some(String::from_utf16_lossy(&name[..len as usize - 1]))
    }
}

/// Whether the installer `setup` may run: Windows trusts its signature, and it is by the
/// publisher of `own` (the running program) where that is signed. A program built and
/// installed by hand is not signed; it takes a release by any trusted publisher (its file
/// already checked against the release's `SHA256SUMS.txt`).
pub fn check_setup(setup: &Path, own: &Path) -> Result<(), String> {
    let theirs = signer(setup)
        .map_err(|e| format!("{}: {e}", setup.display()))?
        .ok_or_else(|| format!("{}: not signed", setup.display()))?;
    match signer(own) {
        Ok(Some(mine)) if mine != theirs => {
            Err(format!("{}: signed by {theirs}, not by {mine}", setup.display()))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program without a signature (this test's own, as built) has none; one changed after
    /// it was signed is refused.
    #[test]
    fn signatures_are_checked() {
        let own = std::env::current_exe().unwrap();
        assert_eq!(signer(&own), Ok(None));
        let e = check_setup(&own, &own).unwrap_err();
        assert!(e.ends_with("not signed"), "{e}");
        // a signed program of Windows (Defender's, where it is there)
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let signed = Path::new(&windows).join(r"System32\MpSigStub.exe");
        if !signed.is_file() {
            return;
        }
        let publisher = signer(&signed).unwrap().unwrap();
        assert!(publisher.contains("O=Microsoft Corporation"), "{publisher}");
        assert_eq!(check_setup(&signed, &own), Ok(()));
        assert_eq!(check_setup(&signed, &signed), Ok(()));
        // the same bytes with one changed
        let dir = std::env::temp_dir().join(format!("paxon-signature-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let changed = dir.join("changed.exe");
        let mut bytes = std::fs::read(&signed).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 0xff;
        std::fs::write(&changed, bytes).unwrap();
        let e = signer(&changed);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(e.is_err(), "{e:?}");
    }
}
