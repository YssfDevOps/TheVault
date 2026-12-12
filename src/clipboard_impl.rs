//! Llamadas Win32 del portapapeles. Separado de `clipboard.rs` para que la lógica se lea sola.
use std::{thread::sleep, time::Duration};

use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
            Ole::CF_UNICODETEXT,
        },
    },
};

use crate::model::VaultError;

pub(crate) const HISTORY: &str = "CanIncludeInClipboardHistory";
pub(crate) const CLOUD: &str = "CanUploadToCloudClipboard";
pub(crate) const EXCLUDE_MONITOR: &str = "ExcludeClipboardContentFromMonitorProcessing";

fn unavailable() -> VaultError {
    VaultError::Io("El portapapeles está ocupado por otro programa; inténtalo de nuevo".into())
}

pub(crate) fn format_id(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(PCWSTR(HSTRING::from(name).as_ptr())) }
}

/// Portapapeles abierto; se cierra al soltarse.
pub(crate) struct Open;

impl Open {
    pub(crate) fn new() -> Result<Open, VaultError> {
        // Otro programa puede tenerlo abierto un instante.
        for _ in 0..20 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Open);
            }
            sleep(Duration::from_millis(15));
        }
        Err(unavailable())
    }

    pub(crate) fn empty(&self) -> Result<(), VaultError> {
        unsafe { EmptyClipboard() }.map_err(|_| unavailable())
    }

    fn set_bytes(&self, format: u32, bytes: &[u8]) -> Result<(), VaultError> {
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|_| unavailable())?;
            let ptr = GlobalLock(mem) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(Some(mem));
                return Err(unavailable());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            let _ = GlobalUnlock(mem);
            // Si funciona, la memoria pasa a ser de Windows.
            if SetClipboardData(format, Some(HANDLE(mem.0))).is_err() {
                let _ = GlobalFree(Some(mem));
                return Err(unavailable());
            }
        }
        Ok(())
    }

    pub(crate) fn set_text(&self, text: &str) -> Result<(), VaultError> {
        let mut wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        let bytes: Vec<u8> = wide.iter().flat_map(|w| w.to_le_bytes()).collect();
        let result = self.set_bytes(u32::from(CF_UNICODETEXT.0), &bytes);
        zeroize::Zeroize::zeroize(&mut wide);
        let mut bytes = bytes;
        zeroize::Zeroize::zeroize(&mut bytes);
        result
    }

    pub(crate) fn set_dword(&self, name: &str, value: u32) -> Result<(), VaultError> {
        self.set_bytes(format_id(name), &value.to_le_bytes())
    }

    pub(crate) fn has(&self, format: u32) -> bool {
        unsafe { IsClipboardFormatAvailable(format) }.is_ok()
    }

    /// Ejecuta `f` sobre los bytes del formato, si existe.
    pub(crate) fn with_bytes<R>(&self, format: u32, f: impl FnOnce(&mut [u8]) -> R) -> Option<R> {
        if !self.has(format) {
            return None;
        }
        unsafe {
            let handle = GetClipboardData(format).ok()?;
            let mem = HGLOBAL(handle.0);
            let ptr = GlobalLock(mem) as *mut u8;
            if ptr.is_null() {
                return None;
            }
            let out = f(std::slice::from_raw_parts_mut(ptr, GlobalSize(mem)));
            let _ = GlobalUnlock(mem);
            Some(out)
        }
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> Option<String> {
        self.with_bytes(u32::from(CF_UNICODETEXT.0), |bytes| {
            let wide: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .take_while(|&w| w != 0)
                .collect();
            String::from_utf16_lossy(&wide)
        })
    }

    /// Sobrescribe con ceros el texto antes de vaciar, para no dejarlo en memoria liberada.
    pub(crate) fn wipe_text(&self) {
        self.with_bytes(u32::from(CF_UNICODETEXT.0), |bytes| {
            for b in bytes.iter_mut() {
                unsafe { std::ptr::write_volatile(b, 0) };
            }
        });
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub(crate) fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
