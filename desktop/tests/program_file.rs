//! What Windows shows about the file of the program, without running it: the icon and the details.

#[cfg(target_env = "msvc")]
#[test]
fn the_program_has_its_icon_and_its_details() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_botbullpen-desktop")).unwrap();
    let icon = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/icon/botbullpen.ico")).unwrap();
    // They are near the end, and the whole file would take half a minute.
    let end = &program[program.len().saturating_sub(8 * 1024 * 1024)..];
    let has = |part: &[u8]| end.windows(part.len()).any(|bytes| bytes == part);
    let wide = |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };

    let count = usize::from(icon[4]);
    assert!(count > 0);
    for entry in icon[6..6 + 16 * count].as_chunks::<16>().0 {
        let at = |start: usize| u32::from_le_bytes(entry[start..start + 4].try_into().unwrap());
        let (length, start) = (at(8) as usize, at(12) as usize);
        assert!(has(&icon[start..start + length]), "size {}", entry[0]);
    }
    for (name, text) in [
        ("ProductName", "BotBullpen"),
        ("FileDescription", env!("CARGO_PKG_DESCRIPTION")),
        ("FileVersion", env!("CARGO_PKG_VERSION")),
    ] {
        assert!(has(&wide(name)) && has(&wide(text)), "{name}");
    }
}
