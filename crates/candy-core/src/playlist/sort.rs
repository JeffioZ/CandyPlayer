//! Natural numeric filename sorting (`EP2` < `EP10`), duration sort, and added-order sort.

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
                b.duration_sec
                    .partial_cmp(&a.duration_sec)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| natural_cmp(&a.title, &b.title))
            });
        }
        PlaylistSortMode::AddedOrder => {}
    }
}

/// Case-insensitive natural numeric string comparator (`EP2.mkv` < `EP10.mkv`).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ca = a.chars().peekable();
    let mut cb = b.chars().peekable();

    loop {
        match (ca.peek().copied(), cb.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(xa), Some(xb)) if xa.is_ascii_digit() && xb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(&d) = ca.peek() {
                    if d.is_ascii_digit() {
                        na.push(d);
                        ca.next();
                    } else {
                        break;
                    }
                }
                let mut nb = String::new();
                while let Some(&d) = cb.peek() {
                    if d.is_ascii_digit() {
                        nb.push(d);
                        cb.next();
                    } else {
                        break;
                    }
                }
                let sa = na.trim_start_matches('0');
                let sb = nb.trim_start_matches('0');
                let ord = sa
                    .len()
                    .cmp(&sb.len())
                    .then_with(|| sa.cmp(sb))
                    .then_with(|| na.len().cmp(&nb.len()));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(xa), Some(xb)) => {
                ca.next();
                cb.next();
                let ord = xa.to_ascii_lowercase().cmp(&xb.to_ascii_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}
