//! What one cluster is rewritten to.

use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation;

use super::super::precompose::compose;
use super::super::width::{cluster_width, is_past_limit};

const JOINER: char = '\u{200D}';

/// One cluster rewritten so that terminals agree on its width. Empty when it
/// takes no cells.
pub fn cluster_to_portable(cluster: &str) -> Cow<'_, str> {
    let cluster = cluster.trim_start_matches(is_variation_selector);
    let Some(first) = cluster.chars().next() else {
        return Cow::Borrowed("");
    };
    if cluster.contains(char::is_control) {
        return Cow::Borrowed(" ");
    }
    if is_emoji(first) && cluster.contains(JOINER) {
        let unjoined = cluster.replace(JOINER, "");
        // Still one cluster, so its joiners joined nothing.
        if unjoined.graphemes(true).nth(1).is_none() {
            return Cow::Owned(cluster_to_portable(&unjoined).into_owned());
        }
        return Cow::Borrowed(&cluster[..first.len_utf8()]);
    }
    let is_dropped = |character: char| {
        is_variation_selector(character)
            || (is_emoji(first) && !is_skin_tone(first) && is_skin_tone(character))
    };
    let text = if cluster.contains(is_dropped) {
        Cow::Owned(cluster.replace(is_dropped, ""))
    } else {
        Cow::Borrowed(cluster)
    };
    if cluster_width(&text) == 0 && !is_past_limit(&text) {
        return Cow::Borrowed("");
    }
    join_marks(&text).map_or(text, Cow::Owned)
}

/// `text` with its first letter and the marks after it as one character, as
/// far as there is one. `None` when there is none.
fn join_marks(text: &str) -> Option<String> {
    let mut remaining_characters = text.chars();
    let first = remaining_characters.next()?;
    let mut letter = first;
    while let Some(joined) = remaining_characters
        .clone()
        .next()
        .and_then(|mark| compose(letter, mark))
    {
        letter = joined;
        remaining_characters.next();
    }
    (letter != first).then(|| format!("{letter}{}", remaining_characters.as_str()))
}

/// Whether a cluster that starts with this character is an emoji. Letters are
/// left out: Indic scripts use the same joiner to shape them.
const fn is_emoji(first: char) -> bool {
    matches!(
        first,
        '\u{A9}'
            | '\u{AE}'
            | '\u{2190}'..='\u{2BFF}'
            | '\u{3030}'
            | '\u{303D}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{1F000}'..='\u{1FAFF}'
    )
}

/// Whether `character` asks for the text or emoji form of what is before it.
pub const fn is_variation_selector(character: char) -> bool {
    matches!(character, '\u{FE0E}' | '\u{FE0F}')
}

const fn is_skin_tone(character: char) -> bool {
    matches!(character, '\u{1F3FB}'..='\u{1F3FF}')
}
