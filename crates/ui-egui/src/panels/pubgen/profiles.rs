//! Re-exports of declarative publication profiles from [`pubgen_core::profiles`],
//! plus UI-state integration tests.

pub use pubgen_core::profiles::{
    BUNDLED_ACADEMIC_MONOGRAPH, BUNDLED_BPS_DDA, BUNDLED_BPS_GENERAL_REPORT, BUNDLED_CORPORATE_ANNUAL, MarginsMm, ProfileGeometry,
    ProfileManager, ProfileNomenclature, ProfileSector, ProfileSheetRouting, ProfileStructure, ProfileTableStyling, ProfileTypography, PubgenProfile,
};

/// Returns all available publication profiles: built-ins followed by any installed add-on profiles.
pub fn all_profiles() -> Vec<PubgenProfile> {
    let mut out = ProfileManager::builtin_profiles();
    for p in super::addons::addon_profiles() {
        if !out.iter().any(|existing| existing.id.eq_ignore_ascii_case(&p.id)) {
            out.push(p);
        }
    }
    out
}

/// Gets a profile by ID, searching installed add-ons and built-ins before falling back to BPS DDA.
pub fn get_profile(id: &str) -> PubgenProfile {
    let id_clean = id.trim();
    if let Some(p) = super::addons::find_addon_profile(id_clean) {
        return p;
    }
    ProfileManager::get_profile(id_clean)
}

#[cfg(test)]
mod tests {
    use super::ProfileManager;

    #[test]
    fn test_profile_application_and_state_sync() {
        let mut st = super::super::state::PubgenState::default();
        let corp = ProfileManager::get_profile("corporate_annual");
        st.apply_profile(corp, true);

        assert_eq!(st.active_profile_id, "corporate_annual");
        assert!(!st.card2_col_numbers, "Column numbers row should be false for corporate annual");
        assert_eq!(st.card2_style, 3, "Style should be 3 (horizontal rules only) for corporate annual");
        assert!(st.profile_user_locked);
    }

    #[test]
    fn test_auto_detect_profile_logic() {
        use super::super::excel::detect_profile_from_sheets;
        assert_eq!(detect_profile_from_sheets(&["COVER", "DIV", "01_01", "C01_01"]), "bps_dda");
        assert_eq!(detect_profile_from_sheets(&["BRS_UTAMA", "Ringkasan"]), "bps_brs");
        assert_eq!(detect_profile_from_sheets(&["BalanceSheet", "Financial_Summary"]), "corporate_annual");
        assert_eq!(detect_profile_from_sheets(&["Pendahuluan", "Metodologi", "Abstrak"]), "academic_monograph");
    }
}
