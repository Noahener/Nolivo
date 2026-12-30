/// Normalizes text for search and tag matching. The stored entry is never
/// changed; only the search index and comparison keys use this.
///
/// Arabic: removes diacritics and tatweel, and unifies alef forms,
/// alef maqsura/yeh and ta marbuta/heh. This favors recall over precision and
/// is provisional until the Phase 0 P3 benchmark measures it.
pub fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !matches!(c,
                '\u{0610}'..='\u{061A}' | '\u{064B}'..='\u{065F}' | '\u{0670}' |
                '\u{06D6}'..='\u{06DC}' | '\u{06DF}'..='\u{06E8}' | '\u{06EA}'..='\u{06ED}' |
                '\u{0640}')
        })
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}
