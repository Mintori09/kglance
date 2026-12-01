use super::*;

#[test]
fn tone_follows_theme_darkness() {
    let tones: Vec<_> = AppTheme::ALL
        .iter()
        .map(|theme| (*theme, ModernTone::for_theme(*theme)))
        .collect();
    assert_eq!(
        tones,
        vec![
            (AppTheme::Dark, ModernTone::Dark),
            (AppTheme::Light, ModernTone::Light),
            (AppTheme::CatppuccinMocha, ModernTone::Dark),
            (AppTheme::CatppuccinLatte, ModernTone::Light),
            (AppTheme::TokyoNight, ModernTone::Dark),
            (AppTheme::GruvboxDark, ModernTone::Dark),
            (AppTheme::Nord, ModernTone::Dark),
            (AppTheme::Dracula, ModernTone::Dark),
            (AppTheme::ProperDark, ModernTone::Dark),
        ]
    );
}
