use crate::ffi;
use crate::types::RectF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum FormFieldType {
    CheckBox,
    RadioButton,
    TextField,
    ComboBox,
    ListBox,
    PushButton,
    Signature,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FormField {
    pub name: String,
    pub field_type: FormFieldType,
    pub value: Option<String>,
    pub default_value: Option<String>,
    pub is_checked: Option<bool>,
    pub rect: Option<RectF>,
}

impl FormFieldType {
    pub fn from_pdfium(raw: i32) -> Option<Self> {
        match raw {
            1 => Some(Self::CheckBox),
            2 => Some(Self::RadioButton),
            3 => Some(Self::TextField),
            4 => Some(Self::ComboBox),
            5 => Some(Self::ListBox),
            6 => Some(Self::PushButton),
            7 => Some(Self::Signature),
            _ => None,
        }
    }
}

fn read_utf16_string(
    handle: pdfium_sys::FPDF_FORMHANDLE,
    index: i32,
    getter: unsafe extern "C" fn(
        pdfium_sys::FPDF_FORMHANDLE,
        std::os::raw::c_int,
        *mut u16,
        std::os::raw::c_int,
    ) -> std::os::raw::c_int,
) -> Option<String> {
    let needed = unsafe { getter(handle, index, std::ptr::null_mut(), 0) };
    if needed < 2 {
        return None;
    }
    let byte_len = needed as usize;
    let mut buf: Vec<u16> = vec![0; byte_len / 2];
    let written = unsafe { getter(handle, index, buf.as_mut_ptr(), byte_len as std::os::raw::c_int) };
    if written < 2 {
        return None;
    }
    let chars = (written / 2) as usize;
    let end = if buf.get(chars - 1) == Some(&0) {
        chars - 1
    } else {
        chars
    };
    let s = String::from_utf16_lossy(&buf[..end]);
    if s.is_empty() { None } else { Some(s) }
}

pub fn extract_form_fields(
    document: &crate::document::Document,
) -> Vec<FormField> {
    let handle = unsafe { ffi!(FPDFDOC_GetFormHandle(document.handle)) };
    if handle.is_null() {
        return Vec::new();
    }

    let count = unsafe { ffi!(FPDFFormField_Count(handle)) };
    let mut fields = Vec::with_capacity(count.max(0) as usize);

    let bindings = pdfium_sys::dynamic::pdfium();

    for i in 0..count {
        let raw_type = unsafe { (bindings.FPDFFormField_GetType)(handle, i) };
        let field_type = match FormFieldType::from_pdfium(raw_type) {
            Some(t) => t,
            None => continue,
        };

        let name =
            read_utf16_string(handle, i, bindings.FPDFFormField_GetName).unwrap_or_default();

        let value = read_utf16_string(handle, i, bindings.FPDFFormField_GetValue);

        let default_value =
            read_utf16_string(handle, i, bindings.FPDFFormField_GetDefaultValue);

        let is_checked = match field_type {
            FormFieldType::CheckBox | FormFieldType::RadioButton => {
                let raw = unsafe { (bindings.FPDFFormField_IsChecked)(handle, i) };
                Some(raw != 0)
            }
            _ => None,
        };

        let rect = {
            let mut r: pdfium_sys::FS_RECTF = unsafe { std::mem::zeroed() };
            let ok = unsafe { (bindings.FPDFFormField_GetRect)(handle, i, &mut r) };
            if ok != 0 {
                Some(RectF {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                })
            } else {
                None
            }
        };

        fields.push(FormField {
            name,
            field_type,
            value,
            default_value,
            is_checked,
            rect,
        });
    }

    unsafe { ffi!(FPDFDOC_CloseFormHandle(handle)) };
    fields
}
