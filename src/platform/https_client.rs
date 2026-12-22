//! Downloads through WinHTTP, which also uses the proxy settings of Windows.

use std::ffi::c_void;

use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::core::{Error, HSTRING, PCWSTR, Result};

use crate::constants::action_constants::SCHEME_HTTPS_PREFIX;
use crate::constants::update_constants::{
    HTTP_CONNECT_TIMEOUT_MILLISECONDS, HTTP_READ_BUFFER_LENGTH, HTTP_RESOLVE_TIMEOUT_MILLISECONDS,
    HTTP_TRANSFER_TIMEOUT_MILLISECONDS, HTTP_USER_AGENT,
};

const HTTP_STATUS_OK: u32 = 200;

struct InternetHandle(*mut c_void);

impl InternetHandle {
    /// Has to be called right after the function that returned `handle`.
    fn new(handle: *mut c_void) -> Result<Self> {
        if handle.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for InternetHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// Blocks until everything has arrived. Fails for any answer but "200 OK" and
/// for more than `maximum_length` bytes. Redirects are followed, but WinHTTP
/// refuses those that leave HTTPS.
pub fn download(url: &str, maximum_length: usize) -> Result<Vec<u8>> {
    let (host, path) = split_https_url(url).ok_or(E_INVALIDARG)?;
    unsafe {
        let session = InternetHandle::new(WinHttpOpen(
            HTTP_USER_AGENT,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(
            session.0,
            HTTP_RESOLVE_TIMEOUT_MILLISECONDS,
            HTTP_CONNECT_TIMEOUT_MILLISECONDS,
            HTTP_TRANSFER_TIMEOUT_MILLISECONDS,
            HTTP_TRANSFER_TIMEOUT_MILLISECONDS,
        )?;
        let connection = InternetHandle::new(WinHttpConnect(
            session.0,
            &HSTRING::from(host),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = InternetHandle::new(WinHttpOpenRequest(
            connection.0,
            PCWSTR::null(),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        if read_status_code(&request)? != HTTP_STATUS_OK {
            return Err(E_FAIL.into());
        }
        read_body(&request, maximum_length)
    }
}

fn split_https_url(url: &str) -> Option<(&str, &str)> {
    let address = url.strip_prefix(SCHEME_HTTPS_PREFIX)?;
    Some(address.split_at(address.find('/')?))
}

fn read_status_code(request: &InternetHandle) -> Result<u32> {
    let mut status_code = 0u32;
    let mut length = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status_code).cast()),
            &mut length,
            std::ptr::null_mut(),
        )?;
    }
    Ok(status_code)
}

fn read_body(request: &InternetHandle, maximum_length: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut buffer = vec![0u8; HTTP_READ_BUFFER_LENGTH];
    loop {
        let mut received = 0u32;
        unsafe {
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut received,
            )?;
        }
        if received == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&buffer[..received as usize]);
        if body.len() > maximum_length {
            return Err(E_FAIL.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_addresses_with_a_path_are_accepted() {
        assert_eq!(split_https_url("https://host.example/a/b"), Some(("host.example", "/a/b")));
        assert_eq!(split_https_url("https://host.example"), None);
        assert_eq!(split_https_url("http://host.example/a"), None);
    }
}
