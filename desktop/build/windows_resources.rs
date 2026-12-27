//! Writes a file of resources of Windows (`.res`), with the icon of the program and the details that Explorer shows in
//! the properties of the file.
//!
//! The formats are the ones of Microsoft:
//! - each resource: <https://learn.microsoft.com/windows/win32/menurc/resourceheader>;
//! - the icon, which is one resource for each size and one for the list of them:
//!   <https://learn.microsoft.com/windows/win32/menurc/resource-file-formats>;
//! - the details: <https://learn.microsoft.com/windows/win32/menurc/vs-versioninfo>.

use std::io::{self, ErrorKind};

const TYPE_ICON: u16 = 3;
const TYPE_GROUP_OF_ICONS: u16 = 14;
const TYPE_VERSION: u16 = 16;

/// Windows shows the icon of a file from the group with the lowest number.
const NUMBER_OF_THE_ONLY_ONE: u16 = 1;

const NEUTRAL_LANGUAGE: u16 = 0;
const PORTUGUESE_OF_BRAZIL: u16 = 0x0416;
const UNICODE: u16 = 1200;

/// A resource without content and without a kind. It tells this format from the one of 16 bits.
const START_OF_THE_FILE: [u8; 32] = [
    0, 0, 0, 0, 32, 0, 0, 0, 0xff, 0xff, 0, 0, 0xff, 0xff, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// The head of a file `.ico`, and of each picture in it.
const ICON_HEAD_BYTES: usize = 6;
const ICON_ENTRY_BYTES: usize = 16;
/// What a picture has the same in the file and in the resource. Only the last field is another one.
const EQUAL_BYTES_OF_AN_ENTRY: usize = 12;

pub struct ProgramDetails<'a> {
    pub product_name: &'a str,
    pub file_name: &'a str,
    /// The Task Manager shows it as the name of the program.
    pub description: &'a str,
    /// As in `Cargo.toml`: three numbers with dots.
    pub version: &'a str,
}

/// The whole file. `icon` is the content of a file `.ico`.
///
/// # Errors
///
/// When the icon or the version is not in its format.
pub fn resource_file(icon: &[u8], details: &ProgramDetails) -> io::Result<Vec<u8>> {
    let mut file = START_OF_THE_FILE.to_vec();
    add_icon(&mut file, icon)?;
    file.extend(resource(
        TYPE_VERSION,
        NUMBER_OF_THE_ONLY_ONE,
        PORTUGUESE_OF_BRAZIL,
        &version_information(details)?,
    ));
    Ok(file)
}

fn resource(kind: u16, number: u16, language: u16, data: &[u8]) -> Vec<u8> {
    const HEAD_BYTES: u32 = 32;
    /// Movable, pure and discardable: what the compiler of Microsoft writes. Windows ignores it.
    const USUAL_MEMORY_FLAGS: u16 = 0x1030;
    /// A number follows, not a name.
    const IS_A_NUMBER: u16 = 0xffff;

    let mut resource = Vec::with_capacity(data.len() + 36);
    resource.extend(length_of(data).to_le_bytes());
    resource.extend(HEAD_BYTES.to_le_bytes());
    for word in [IS_A_NUMBER, kind, IS_A_NUMBER, number] {
        resource.extend(word.to_le_bytes());
    }
    resource.extend(0_u32.to_le_bytes());
    resource.extend(USUAL_MEMORY_FLAGS.to_le_bytes());
    resource.extend(language.to_le_bytes());
    resource.extend([0; 8]);
    resource.extend(data);
    align(&mut resource);
    resource
}

fn add_icon(file: &mut Vec<u8>, icon: &[u8]) -> io::Result<()> {
    let is_broken = || io::Error::new(ErrorKind::InvalidData, "the file of the icon is broken");
    let (head, rest) = icon
        .split_at_checked(ICON_HEAD_BYTES)
        .ok_or_else(is_broken)?;
    // Zero, the type "icon" and how many pictures there are.
    let &[0, 0, 1, 0, count, 0] = head else {
        return Err(is_broken());
    };
    let entries = rest
        .get(..usize::from(count) * ICON_ENTRY_BYTES)
        .ok_or_else(is_broken)?;

    let mut group = head.to_vec();
    for (number, entry) in (1_u16..).zip(entries.as_chunks::<ICON_ENTRY_BYTES>().0) {
        let picture = number_at(entry, 8)
            .zip(number_at(entry, 12))
            .and_then(|(length, start)| icon.get(start..)?.get(..length))
            .ok_or_else(is_broken)?;
        file.extend(resource(TYPE_ICON, number, NEUTRAL_LANGUAGE, picture));
        // In the file it ends with the place of the picture, and here with its number.
        group.extend(&entry[..EQUAL_BYTES_OF_AN_ENTRY]);
        group.extend(number.to_le_bytes());
    }
    file.extend(resource(
        TYPE_GROUP_OF_ICONS,
        NUMBER_OF_THE_ONLY_ONE,
        NEUTRAL_LANGUAGE,
        &group,
    ));
    Ok(())
}

fn number_at(bytes: &[u8], start: usize) -> Option<usize> {
    let number = u32::from_le_bytes(*bytes.get(start..)?.first_chunk()?);
    usize::try_from(number).ok()
}

fn version_information(details: &ProgramDetails) -> io::Result<Vec<u8>> {
    let texts = [
        ("FileDescription", details.description),
        ("FileVersion", details.version),
        ("InternalName", details.product_name),
        ("OriginalFilename", details.file_name),
        ("ProductName", details.product_name),
        ("ProductVersion", details.version),
    ];
    let texts = texts
        .into_iter()
        .map(|(name, text)| block(name, &Value::Text(text), &[]))
        .collect::<Vec<_>>();
    let language = format!("{PORTUGUESE_OF_BRAZIL:04X}{UNICODE:04X}");
    let table = block(&language, &Value::None, &texts);

    let mut translation = PORTUGUESE_OF_BRAZIL.to_le_bytes().to_vec();
    translation.extend(UNICODE.to_le_bytes());
    let translation = block("Translation", &Value::Bytes(&translation), &[]);

    Ok(block(
        "VS_VERSION_INFO",
        &Value::Bytes(&fixed_information(details.version)?),
        &[
            block("StringFileInfo", &Value::None, &[table]),
            block("VarFileInfo", &Value::None, &[translation]),
        ],
    ))
}

enum Value<'a> {
    None,
    Text(&'a str),
    Bytes(&'a [u8]),
}

/// Each part of the version information has this same shape: three numbers, its name, its value and what is inside.
fn block(name: &str, value: &Value, children: &[Vec<u8>]) -> Vec<u8> {
    let (length, is_text, value) = match value {
        Value::None => (0, 1_u16, Vec::new()),
        // The length of a text counts characters of two bytes, and not bytes.
        Value::Text(text) => {
            let text = wide(text);
            (text.len() / 2, 1, text)
        }
        Value::Bytes(bytes) => (bytes.len(), 0, bytes.to_vec()),
    };
    let mut block = vec![0; 2];
    block.extend(short(length).to_le_bytes());
    block.extend(is_text.to_le_bytes());
    block.extend(wide(name));
    align(&mut block);
    block.extend(value);
    for child in children {
        align(&mut block);
        block.extend(child);
    }
    let length = short(block.len()).to_le_bytes();
    block[..2].copy_from_slice(&length);
    block
}

/// The same for programs that read numbers instead of texts.
fn fixed_information(version: &str) -> io::Result<Vec<u8>> {
    const SIGNATURE: u32 = 0xfeef_04bd;
    const VERSION_OF_THIS_FORMAT: u32 = 0x0001_0000;
    const EVERY_FLAG: u32 = 0x3f;
    const WINDOWS_32_OR_64_BITS: u32 = 0x0004_0004;
    const PROGRAM: u32 = 1;

    let is_broken = || io::Error::new(ErrorKind::InvalidData, "the version is not three numbers");
    let numbers = version
        .split('.')
        .map(str::parse::<u16>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| is_broken())?;
    let [major, minor, patch] = numbers[..] else {
        return Err(is_broken());
    };
    let high = u32::from(major) << 16 | u32::from(minor);
    let low = u32::from(patch) << 16;
    let fields = [
        SIGNATURE,
        VERSION_OF_THIS_FORMAT,
        // Of the file and of the product.
        high,
        low,
        high,
        low,
        EVERY_FLAG,
        // It is not a test version.
        0,
        WINDOWS_32_OR_64_BITS,
        PROGRAM,
        0,
        // No date.
        0,
        0,
    ];
    Ok(fields.into_iter().flat_map(u32::to_le_bytes).collect())
}

/// In the characters of Windows, with a zero at the end.
fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Everything starts at a multiple of four bytes.
fn align(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

/// The details are short texts of `Cargo.toml`.
fn short(length: usize) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}

fn length_of(data: &[u8]) -> u32 {
    u32::try_from(data.len()).unwrap_or(u32::MAX)
}
