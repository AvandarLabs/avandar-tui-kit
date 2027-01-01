//! What Windows wants to know about a program before it can start it.

use std::{
    ffi::OsString,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

/// What Windows tries when `PATHEXT` names nothing.
const DEFAULT_PATH_EXTENSIONS: &str = ".COM;.EXE;.BAT;.CMD";

/// The endings in `PATHEXT`, or those of a plain Windows when it has none. An
/// empty list would let a file without an ending count as a program.
pub fn split_path_extensions(path_extensions: Option<&str>) -> Vec<OsString> {
    let extensions = split_extensions(path_extensions.unwrap_or_default());
    if extensions.is_empty() {
        return split_extensions(DEFAULT_PATH_EXTENSIONS);
    }
    extensions
}

fn split_extensions(list: &str) -> Vec<OsString> {
    list.split(';')
        .map(str::trim)
        .filter(|extension| extension.len() > 1 && extension.starts_with('.'))
        .map(OsString::from)
        .collect()
}

/// Whether only `cmd.exe` can run the file.
pub fn is_command_script(program: &Path) -> bool {
    program.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat")
    })
}

/// Whether a Windows program is one for a console, as its header says. An
/// error means that this is not a program, or that it cannot be read.
pub fn is_console_program(file: &mut (impl Read + Seek)) -> io::Result<bool> {
    const HEADER_OFFSET: u64 = 0x3c;
    const SUBSYSTEM_OFFSET: i64 = 20 + 68;
    const CONSOLE_SUBSYSTEM: u16 = 3;

    let not_a_program = || io::Error::from(io::ErrorKind::InvalidData);
    if read_bytes::<2>(file)? != *b"MZ" {
        return Err(not_a_program());
    }
    file.seek(SeekFrom::Start(HEADER_OFFSET))?;
    let header_start = u32::from_le_bytes(read_bytes(file)?);
    file.seek(SeekFrom::Start(header_start.into()))?;
    if read_bytes::<4>(file)? != *b"PE\0\0" {
        return Err(not_a_program());
    }
    file.seek(SeekFrom::Current(SUBSYSTEM_OFFSET))?;
    Ok(u16::from_le_bytes(read_bytes(file)?) == CONSOLE_SUBSYSTEM)
}

fn read_bytes<const LENGTH: usize>(file: &mut impl Read) -> io::Result<[u8; LENGTH]> {
    let mut bytes = [0; LENGTH];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
