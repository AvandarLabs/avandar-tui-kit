//! The escape sequence that asks a terminal to set the clipboard.

/// How OSC 52 is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Osc52Form {
    /// The sequence itself.
    Plain,
    /// Wrapped so that tmux passes it on without reading it.
    TmuxPassthrough,
    /// Both, one after the other.
    PlainAndPassthrough,
}

/// The bytes that set the clipboard to `text`, with no size limit.
#[must_use]
pub fn build_osc52(text: &str, form: Osc52Form) -> Vec<u8> {
    let plain = format!("\x1b]52;c;{}\x07", encode_base64(text.as_bytes()));
    let passthrough = format!("\x1bPtmux;{}\x1b\\", plain.replace('\x1b', "\x1b\x1b"));
    match form {
        Osc52Form::Plain => plain,
        Osc52Form::TmuxPassthrough => passthrough,
        Osc52Form::PlainAndPassthrough => plain + &passthrough,
    }
    .into_bytes()
}

/// Standard Base64 with padding, as OSC 52 asks for.
pub(super) fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0; 4];
        group[1..=chunk.len()].copy_from_slice(chunk);
        let group = u32::from_be_bytes(group);
        for position in 0..4 {
            text.push(if position <= chunk.len() {
                let index = (group >> (18 - 6 * position)) & 0x3f;
                char::from(ALPHABET[index as usize])
            } else {
                '='
            });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_examples_of_its_standard() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
            ("é 界 🦀", "w6kg55WMIPCfpoA="),
        ];
        for (text, encoded) in cases {
            assert_eq!(encode_base64(text.as_bytes()), encoded, "{text}");
        }
    }

    #[test]
    fn each_form_has_its_exact_bytes() {
        let plain = "\x1b]52;c;Zm9v\x07";
        let passthrough = "\x1bPtmux;\x1b\x1b]52;c;Zm9v\x07\x1b\\";
        let cases = [
            (Osc52Form::Plain, plain.to_owned()),
            (Osc52Form::TmuxPassthrough, passthrough.to_owned()),
            (
                Osc52Form::PlainAndPassthrough,
                format!("{plain}{passthrough}"),
            ),
        ];
        for (form, bytes) in cases {
            assert_eq!(build_osc52("foo", form), bytes.as_bytes(), "{form:?}");
        }
    }
}
