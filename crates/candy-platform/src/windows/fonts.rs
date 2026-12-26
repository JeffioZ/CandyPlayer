//! Asynchronous-friendly DirectWrite system font enumerator (zero `fontconfig` disk scan, filters `@` vertical & symbol fonts).

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory,
};

const EXCLUDED_SYMBOL_FAMILIES: &[&str] = &[
    "Wingdings",
    "Wingdings 2",
    "Wingdings 3",
    "Webdings",
    "Symbol",
    "Marlett",
    "Segoe MDL2 Assets",
    "Segoe Fluent Icons",
    "HoloLens MDL2 Assets",
];

pub fn enumerate_directwrite_fonts() -> Vec<String> {
    let Ok(factory) =
        (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) })
    else {
        return Vec::new();
    };
    let mut collection = None;
    if unsafe { factory.GetSystemFontCollection(&mut collection, false) }.is_err() {
        return Vec::new();
    }
    let Some(coll) = collection else {
        return Vec::new();
    };

    let count = unsafe { coll.GetFontFamilyCount() };
    let mut names = Vec::with_capacity(count as usize);

    for idx in 0..count {
        let Ok(family) = (unsafe { coll.GetFontFamily(idx) }) else {
            continue;
        };
        if let Ok(family_names) = unsafe { family.GetFamilyNames() }
            && let Some(name) = extract_preferred_localized_name(&family_names)
            && !name.starts_with('@')
            && !EXCLUDED_SYMBOL_FAMILIES
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&name))
        {
            names.push(name);
        }
    }

    names.sort_by_key(|a| a.to_lowercase());
    names.dedup();
    names
}

fn extract_preferred_localized_name(
    names: &windows::Win32::Graphics::DirectWrite::IDWriteLocalizedStrings,
) -> Option<String> {
    let count = unsafe { names.GetCount() };
    if count == 0 {
        return None;
    }
    let mut chosen_idx = 0u32;
    for locale in ["zh-cn", "en-us"] {
        let wide: Vec<u16> = locale.encode_utf16().chain(std::iter::once(0)).collect();
        let mut idx = 0u32;
        let mut exists = false.into();
        if unsafe {
            names.FindLocaleName(
                windows::core::PCWSTR(wide.as_ptr()),
                &mut idx,
                &mut exists,
            )
        }
        .is_ok()
            && exists.as_bool()
        {
            chosen_idx = idx;
            break;
        }
    }
    let len = unsafe { names.GetStringLength(chosen_idx) }.ok()?;
    let mut buf = vec![0u16; (len + 1) as usize];
    unsafe { names.GetString(chosen_idx, &mut buf) }.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}
