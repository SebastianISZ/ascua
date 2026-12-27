//! Definiciones COM y ABI x64 exactas de `xamlom.h` (Windows SDK), sin dependencias externas.
#![allow(dead_code)]

use std::ffi::c_void;

#[link(name = "oleaut32")]
extern "system" {
    fn SysAllocString(psz: *const u16) -> *mut u16;
    fn SysFreeString(bstr: *mut u16);
    fn SysStringLen(bstr: *const u16) -> u32;
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoTaskMemFree(pv: *mut c_void);
}

pub type HResult = i32;
pub type InstanceHandle = u64;
pub type Bstr = *const u16;

pub const S_OK: HResult = 0;
pub const S_FALSE: HResult = 1;
pub const E_NOINTERFACE: HResult = -2147467262; // 0x80004002
pub const E_POINTER: HResult = -2147467261; // 0x80004003
pub const E_FAIL: HResult = -2147467259; // 0x80004005
pub const E_OUTOFMEMORY: HResult = -2147024882; // 0x8007000E
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = -2147221231; // 0x80040111
pub const CLASS_E_NOAGGREGATION: HResult = -2147221232; // 0x80040110

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Guid {
    pub d1: u32,
    pub d2: u16,
    pub d3: u16,
    pub d4: [u8; 8],
}

/// CLSID propio de Ascua TAP (generado para este modulo).
pub const CLSID_ASCUA_TAP: Guid = Guid {
    d1: 0x7A4C_91E2,
    d2: 0x5B3D,
    d3: 0x4F81,
    d4: [0x92, 0xA6, 0x1E, 0x84, 0xC3, 0x50, 0xD7, 0x2B],
};

pub const IID_IUNKNOWN: Guid = Guid {
    d1: 0x0000_0000,
    d2: 0x0000,
    d3: 0x0000,
    d4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const IID_ICLASSFACTORY: Guid = Guid {
    d1: 0x0000_0001,
    d2: 0x0000,
    d3: 0x0000,
    d4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const IID_IOBJECTWITHSITE: Guid = Guid {
    d1: 0xFC48_01A3,
    d2: 0x2BA9,
    d3: 0x11CF,
    d4: [0xA2, 0x29, 0x00, 0xAA, 0x00, 0x3D, 0x73, 0x52],
};

pub const IID_IXAMLDIAGNOSTICS: Guid = Guid {
    d1: 0x18C9_E2B6,
    d2: 0x3F43,
    d3: 0x4116,
    d4: [0x9F, 0x2B, 0xFF, 0x93, 0x5D, 0x77, 0x70, 0xD2],
};

pub const IID_IVISUALTREESERVICE: Guid = Guid {
    d1: 0xA593_B11A,
    d2: 0xD17F,
    d3: 0x48BB,
    d4: [0x8F, 0x66, 0x83, 0x91, 0x07, 0x31, 0xC8, 0xA5],
};

pub const IID_IVISUALTREESERVICECALLBACK: Guid = Guid {
    d1: 0xAA7A_8931,
    d2: 0x80E4,
    d3: 0x4FEC,
    d4: [0x8F, 0x3B, 0x55, 0x3F, 0x87, 0xB4, 0x96, 0x6E],
};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParentChildRelation {
    pub parent: InstanceHandle,
    pub child: InstanceHandle,
    pub child_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SourceInfo {
    pub file_name: Bstr,
    pub line_number: u32,
    pub column_number: u32,
    pub char_position: u32,
    pub hash: Bstr,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VisualElement {
    pub handle: InstanceHandle,
    pub src_info: SourceInfo,
    pub tipo: Bstr,
    pub name: Bstr,
    pub num_children: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PropertyChainSource {
    pub handle: InstanceHandle,
    pub target_type: Bstr,
    pub name: Bstr,
    pub source: i32,
    pub src_info: SourceInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PropertyChainValue {
    pub index: u32,
    pub tipo: Bstr,
    pub declaring_type: Bstr,
    pub value_type: Bstr,
    pub item_type: Bstr,
    pub value: Bstr,
    pub overridden: i32,
    pub metadata_bits: i64,
    pub property_name: Bstr,
    pub property_chain_index: u32,
}

pub struct BstrPropio(*mut u16);

impl BstrPropio {
    pub unsafe fn nuevo(s: &str) -> Option<Self> {
        let w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
        let p = SysAllocString(w.as_ptr());
        (!p.is_null()).then_some(BstrPropio(p))
    }
    pub fn ptr(&self) -> Bstr {
        self.0 as Bstr
    }
}

impl Drop for BstrPropio {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { SysFreeString(self.0) };
        }
    }
}

pub unsafe fn liberar_bstr(p: Bstr) {
    if !p.is_null() {
        SysFreeString(p as *mut u16);
    }
}

/// Lee un BSTR COM sin liberarlo (parametro [in]) usando `SysStringLen` de oleaut32.
pub unsafe fn bstr_a_string(p: Bstr) -> String {
    if p.is_null() {
        return String::new();
    }
    let n = (SysStringLen(p) as usize).min(512);
    if n == 0 {
        return String::new();
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

/// Obtiene un puntero de metodo de la vtable de un objeto COM.
pub unsafe fn vtable_fn(obj: *mut c_void, idx: usize) -> *const c_void {
    let vt = *(obj as *const *const *const c_void);
    *vt.add(idx)
}

pub unsafe fn com_query_interface(obj: *mut c_void, iid: &Guid) -> Option<*mut c_void> {
    if obj.is_null() {
        return None;
    }
    let f: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HResult =
        std::mem::transmute(vtable_fn(obj, 0));
    let mut out: *mut c_void = std::ptr::null_mut();
    if f(obj, iid as *const Guid, &mut out) >= 0 && !out.is_null() {
        Some(out)
    } else {
        None
    }
}

pub unsafe fn com_release(obj: *mut c_void) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(vtable_fn(obj, 2));
        f(obj);
    }
}

/// IVisualTreeService::AdviseVisualTreeChange (vtable slot 3).
pub unsafe fn vts_advise(vts: *mut c_void, cb: *mut c_void) -> HResult {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HResult =
        std::mem::transmute(vtable_fn(vts, 3));
    f(vts, cb)
}

/// IVisualTreeService::UnadviseVisualTreeChange (vtable slot 4).
pub unsafe fn vts_unadvise(vts: *mut c_void, cb: *mut c_void) -> HResult {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HResult =
        std::mem::transmute(vtable_fn(vts, 4));
    f(vts, cb)
}

/// IVisualTreeService::CreateInstance (vtable slot 6).
pub unsafe fn vts_create_instance(vts: *mut c_void, tipo: &str, init: &str) -> Result<InstanceHandle, HResult> {
    let f: unsafe extern "system" fn(*mut c_void, Bstr, Bstr, *mut InstanceHandle) -> HResult =
        std::mem::transmute(vtable_fn(vts, 6));
    let Some(bt) = BstrPropio::nuevo(tipo) else { return Err(E_OUTOFMEMORY) };
    let Some(bi) = BstrPropio::nuevo(init) else { return Err(E_OUTOFMEMORY) };
    let mut h: InstanceHandle = 0;
    let hr = f(vts, bt.ptr(), bi.ptr(), &mut h);
    if hr >= 0 { Ok(h) } else { Err(hr) }
}

/// IVisualTreeService::GetPropertyValuesChain (vtable slot 7).
/// Devuelve lista de (index, property_name, value_type, current_value, overridden) y libera toda memoria COM.
pub unsafe fn vts_propiedades(vts: *mut c_void, handle: InstanceHandle) -> Result<Vec<(u32, String, String, String, bool)>, HResult> {
    let f: unsafe extern "system" fn(
        *mut c_void,
        InstanceHandle,
        *mut u32,
        *mut *mut PropertyChainSource,
        *mut u32,
        *mut *mut PropertyChainValue,
    ) -> HResult = std::mem::transmute(vtable_fn(vts, 7));

    let (mut n_src, mut p_src): (u32, *mut PropertyChainSource) = (0, std::ptr::null_mut());
    let (mut n_val, mut p_val): (u32, *mut PropertyChainValue) = (0, std::ptr::null_mut());
    let hr = f(vts, handle, &mut n_src, &mut p_src, &mut n_val, &mut p_val);
    if hr < 0 {
        return Err(hr);
    }

    struct Libera {
        p_src: *mut PropertyChainSource,
        n_src: usize,
        p_val: *mut PropertyChainValue,
        n_val: usize,
    }
    impl Drop for Libera {
        fn drop(&mut self) {
            unsafe {
                if !self.p_val.is_null() {
                    for v in std::slice::from_raw_parts(self.p_val, self.n_val) {
                        liberar_bstr(v.tipo);
                        liberar_bstr(v.declaring_type);
                        liberar_bstr(v.value_type);
                        liberar_bstr(v.item_type);
                        liberar_bstr(v.value);
                        liberar_bstr(v.property_name);
                    }
                    CoTaskMemFree(self.p_val as *mut c_void);
                }
                if !self.p_src.is_null() {
                    for s in std::slice::from_raw_parts(self.p_src, self.n_src) {
                        liberar_bstr(s.target_type);
                        liberar_bstr(s.name);
                        liberar_bstr(s.src_info.file_name);
                        liberar_bstr(s.src_info.hash);
                    }
                    CoTaskMemFree(self.p_src as *mut c_void);
                }
            }
        }
    }

    let _guard = Libera { p_src, n_src: n_src as usize, p_val, n_val: n_val as usize };
    let mut out = Vec::new();
    if !p_val.is_null() {
        for v in std::slice::from_raw_parts(p_val, n_val as usize) {
            out.push((
                v.index,
                bstr_a_string(v.property_name),
                bstr_a_string(v.value_type),
                bstr_a_string(v.value),
                v.overridden != 0,
            ));
        }
    }
    Ok(out)
}

/// IVisualTreeService::SetProperty (vtable slot 8).
pub unsafe fn vts_set_property(vts: *mut c_void, handle: InstanceHandle, val: InstanceHandle, index: u32) -> HResult {
    let f: unsafe extern "system" fn(*mut c_void, InstanceHandle, InstanceHandle, u32) -> HResult =
        std::mem::transmute(vtable_fn(vts, 8));
    f(vts, handle, val, index)
}

/// IVisualTreeService::ClearProperty (vtable slot 9).
pub unsafe fn vts_clear_property(vts: *mut c_void, handle: InstanceHandle, index: u32) -> HResult {
    let f: unsafe extern "system" fn(*mut c_void, InstanceHandle, u32) -> HResult =
        std::mem::transmute(vtable_fn(vts, 9));
    f(vts, handle, index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    #[test]
    fn abi_x64_coincide_con_xamlom() {
        assert_eq!(size_of::<Guid>(), 16);
        assert_eq!(size_of::<ParentChildRelation>(), 24);
        assert_eq!(align_of::<ParentChildRelation>(), 8);
        assert_eq!(size_of::<SourceInfo>(), 32);
        assert_eq!(align_of::<SourceInfo>(), 8);
        assert_eq!(size_of::<VisualElement>(), 64);
        assert_eq!(align_of::<VisualElement>(), 8);
        assert_eq!(size_of::<PropertyChainSource>(), 64);
        assert_eq!(align_of::<PropertyChainSource>(), 8);
        assert_eq!(size_of::<PropertyChainValue>(), 80);
        assert_eq!(align_of::<PropertyChainValue>(), 8);
    }
}
