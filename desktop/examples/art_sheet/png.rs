//! The smallest PNG that a viewer accepts: the pixels are stored without compression. So the art can be seen without
//! a new library or feature.

use std::fs;
use std::io;
use std::path::Path;

/// The most that one stored block can have.
const LARGEST_BLOCK: usize = 65_535;

/// Each pixel is red, green and blue, and the opacity when there is a fourth byte.
pub fn write<const CHANNELS: usize>(
    path: &Path,
    width: i32,
    pixels: &[[u8; CHANNELS]],
) -> io::Result<()> {
    const COLORS: u8 = 2;
    const COLORS_AND_OPACITY: u8 = 6;

    let row_length = usize::try_from(width).unwrap_or(1).max(1);
    let height = u32::try_from(pixels.len() / row_length).unwrap_or(0);
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    let kind = if CHANNELS == 4 {
        COLORS_AND_OPACITY
    } else {
        COLORS
    };
    // Eight bits for each one.
    header.extend([8, kind, 0, 0, 0]);
    // Each row starts with a zero: it has no filter.
    let rows: Vec<u8> = pixels
        .chunks(row_length)
        .flat_map(|row| [0].into_iter().chain(row.iter().flatten().copied()))
        .collect();
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    add_chunk(&mut file, *b"IHDR", &header);
    add_chunk(&mut file, *b"IDAT", &stored(&rows));
    add_chunk(&mut file, *b"IEND", &[]);
    fs::write(path, file)
}

fn stored(data: &[u8]) -> Vec<u8> {
    let mut stream = vec![0x78, 0x01];
    let mut blocks = data.chunks(LARGEST_BLOCK).peekable();
    while let Some(block) = blocks.next() {
        stream.push(u8::from(blocks.peek().is_none()));
        let length = u16::try_from(block.len()).unwrap_or(u16::MAX);
        stream.extend(length.to_le_bytes());
        stream.extend((!length).to_le_bytes());
        stream.extend(block);
    }
    let (low, high) = data.iter().fold((1_u32, 0_u32), |(low, high), byte| {
        let low = (low + u32::from(*byte)) % 65_521;
        (low, (high + low) % 65_521)
    });
    stream.extend(((high << 16) | low).to_be_bytes());
    stream
}

fn add_chunk(file: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    file.extend(u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
    let start = file.len();
    file.extend(kind);
    file.extend(data);
    let checksum = file[start..].iter().fold(u32::MAX, |checksum, byte| {
        (0..8).fold(checksum ^ u32::from(*byte), |value, _| {
            (value >> 1) ^ (0xedb8_8320 * (value & 1))
        })
    });
    file.extend((!checksum).to_be_bytes());
}
