//! Natural numeric filename sorting (`EP2` < `EP10`), NaN-safe duration sort, and added-order sort.

use crate::storage::playlist_repo::PlaylistItem;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaylistSortMode {
    #[default]
    NaturalNameAsc,
    NaturalNameDesc,
    DurationDesc,
    AddedOrder,
}

#[inline]
fn clean_duration(d: f64) -> f64 {
    if d.is_finite() { d } else { -1.0 }
}

pub fn sort_playlist_items(items: &mut [PlaylistItem], mode: PlaylistSortMode) {
    match mode {
        PlaylistSortMode::NaturalNameAsc => {
            items.sort_by(|a, b| natural_cmp(&a.title, &b.title));
        }
        PlaylistSortMode::NaturalNameDesc => {
            items.sort_by(|a, b| natural_cmp(&b.title, &a.title));
        }
        PlaylistSortMode::DurationDesc => {
            items.sort_by(|a, b| {
                clean_duration(b.duration_sec)
                    .total_cmp(&clean_duration(a.duration_sec))
                    .then_with(|| natural_cmp(&a.title, &b.title))
            });
        }
        PlaylistSortMode::AddedOrder => {}
    }
}

/// Zero-allocation case-insensitive natural numeric string comparator (`EP2.mkv` < `EP10.mkv`).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ba = a.as_bytes();
    let bb = b.as_bytes();
    let (mut ia, mut ib) = (0usize, 0usize);

    while ia < ba.len() && ib < bb.len() {
        let ca = ba[ia];
        let cb = bb[ib];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let sa = ia;
            while ia < ba.len() && ba[ia].is_ascii_digit() {
                ia += 1;
            }
            let sb = ib;
            while ib < bb.len() && bb[ib].is_ascii_digit() {
                ib += 1;
            }
            let mut ta = sa;
            while ta < ia && ba[ta] == b'0' {
                ta += 1;
            }
            let mut tb = sb;
            while tb < ib && bb[tb] == b'0' {
                tb += 1;
            }
            let ord = (ia - ta)
                .cmp(&(ib - tb))
                .then_with(|| ba[ta..ia].cmp(&bb[tb..ib]))
                .then_with(|| (ia - sa).cmp(&(ib - sb)));
            if ord != Ordering::Equal {
                return ord;
            }
        } else if ca < 0x80 && cb < 0x80 {
            let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
            if ord != Ordering::Equal {
                return ord;
            }
            ia += 1;
            ib += 1;
        } else {
            let xa = a[ia..].chars().next().unwrap();
            let xb = b[ib..].chars().next().unwrap();
            let ord = xa.to_ascii_lowercase().cmp(&xb.to_ascii_lowercase());
            if ord != Ordering::Equal {
                return ord;
            }
            ia += xa.len_utf8();
            ib += xb.len_utf8();
        }
    }
    (ba.len() - ia).cmp(&(bb.len() - ib))
}
