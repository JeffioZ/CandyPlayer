//! Dynamic SDR <-> HDR ~120nit UI brightness resolver.

use crate::theme::tokens::ThemeTokens;

pub fn resolve_tokens(hdr_active_on_display: bool, soft_dim_enabled: bool) -> ThemeTokens {
    if hdr_active_on_display && soft_dim_enabled {
        ThemeTokens::hdr_dimmed_120nit()
    } else {
        ThemeTokens::sdr_mineral_cobalt()
    }
}
