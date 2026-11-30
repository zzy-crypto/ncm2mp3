use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::UI::Shell::{
    ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn open(path: &Path) -> Result<(), String> {
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // The window thread has an OLE apartment for Windows file drag-and-drop.
    // ShellExecuteW uses the associated app when the verb and arguments are null.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            path.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result > 32 {
        Ok(())
    } else {
        Err(format!("Windows 无法打开此路径（错误代码 {result}）"))
    }
}

pub fn reveal(path: &Path) -> Result<(), String> {
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // The path buffer lives through the call, and the returned PIDL is owned here.
    let item = unsafe { ILCreateFromPathW(path.as_ptr()) };
    if item.is_null() {
        return Err("Windows 无法找到此文件。".into());
    }
    // With zero separate children, Explorer selects this item in its parent.
    let result = unsafe {
        let result = SHOpenFolderAndSelectItems(item, 0, null(), 0);
        ILFree(item);
        result
    };
    if result < 0 {
        Err(format!("资源管理器无法选中文件（错误代码 {result:#010X}）"))
    } else {
        Ok(())
    }
}
