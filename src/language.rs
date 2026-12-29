use std::sync::atomic::{AtomicBool, Ordering};
static SWEDISH: AtomicBool = AtomicBool::new(false);
#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}
pub fn select(mode: &str) {
    let sv = match mode {
        "sv" => true,
        "en" => false,
        _ => unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x1d },
    };
    SWEDISH.store(sv, Ordering::Relaxed);
}
pub fn sv() -> bool {
    SWEDISH.load(Ordering::Relaxed)
}
pub fn tr<'a>(sv_text: &'a str, en_text: &'a str) -> &'a str {
    if sv() {
        sv_text
    } else {
        en_text
    }
}

#[test]
fn explicit_language_selection() {
    select("sv");
    assert_eq!(tr("På", "On"), "På");
    select("en");
    assert_eq!(tr("På", "On"), "On");
    select("auto");
    assert_eq!(sv(), unsafe { GetUserDefaultUILanguage() } & 0x3ff == 29);
}
