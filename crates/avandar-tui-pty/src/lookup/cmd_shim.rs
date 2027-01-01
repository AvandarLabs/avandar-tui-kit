//! The line `cmd.exe` gets for a `.cmd` or `.bat`.
//!
//! The text goes through `cmd.exe` twice, for the script's line and for the
//! script's own `%*`, and then through the program's argument parser. The line
//! travels in a variable, which `cmd.exe` replaces once without looking for
//! variables in the result, so a percent sign needs nothing.

use std::{ffi::OsString, path::Path};

use crate::PtyError;

/// Where `cmd.exe` stops reading a line.
const MAX_LINE_UNITS: usize = 8191;

/// The line that runs `script` with exactly these `arguments`.
///
/// # Errors
///
/// [`PtyError::Unsupported`] for what `cmd.exe` cannot carry.
pub fn build_command_line(script: &Path, arguments: &[OsString]) -> Result<String, PtyError> {
    let mut line = quote_for_cmd(to_text(script.to_str())?)?;
    for argument in arguments {
        line.push(' ');
        line.push_str(&quote_for_cmd(to_text(argument.to_str())?)?);
    }
    if line.encode_utf16().count() > MAX_LINE_UNITS {
        return Err(PtyError::Unsupported {
            what: "a command script with a line this long",
        });
    }
    Ok(line)
}

fn to_text(text: Option<&str>) -> Result<&str, PtyError> {
    text.ok_or(PtyError::Unsupported {
        what: "a command script with an argument that is not Unicode",
    })
}

/// `argument` in double quotes. The argument parser halves backslashes only
/// before a quote, so they are doubled there and at the end. A quote closes the
/// quoted part, stands alone as `\^^^"`, of which each pass through `cmd.exe`
/// takes one layer of carets, and opens the next part.
fn quote_for_cmd(argument: &str) -> Result<String, PtyError> {
    if argument.contains(['\0', '\r', '\n']) {
        return Err(PtyError::Unsupported {
            what: "a command script with a line break in an argument",
        });
    }
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    let mut num_backslashes = 0;
    for character in argument.chars() {
        match character {
            '\\' => num_backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', num_backslashes));
                quoted.push_str("\"\\^^^\"\"");
                num_backslashes = 0;
                continue;
            }
            _ => num_backslashes = 0,
        }
        quoted.push(character);
    }
    quoted.extend(std::iter::repeat_n('\\', num_backslashes));
    quoted.push('"');
    Ok(quoted)
}

#[cfg(test)]
mod tests;
