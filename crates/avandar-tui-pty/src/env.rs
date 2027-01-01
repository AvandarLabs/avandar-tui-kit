//! The variables a child gets.

mod defaults;

use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fmt,
};

use defaults::PlatformVariables;
pub use defaults::{DEFAULT_ENVIRONMENT_NAMES, DEFAULT_ENVIRONMENT_PREFIXES};

/// `TERM` describes the pane, so the app's own value never passes.
const TERMINAL_NAME_VARIABLE: &str = "TERM";

/// Which variables a child gets.
#[derive(Clone, PartialEq, Eq)]
pub struct PaneEnvironment {
    is_inherited: bool,
    allowed_names: Vec<OsString>,
    allowed_prefixes: Vec<OsString>,
    excluded_names: Vec<OsString>,
    variables: Vec<(OsString, OsString)>,
}

/// Shows the kind and how many names, prefixes and variables were given.
impl fmt::Debug for PaneEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneEnvironment")
            .field("is_inherited", &self.is_inherited)
            .field("num_allowed_names", &self.allowed_names.len())
            .field("num_allowed_prefixes", &self.allowed_prefixes.len())
            .field("num_excluded_names", &self.excluded_names.len())
            .field("num_variables", &self.variables.len())
            .finish()
    }
}

/// The same as [`PaneEnvironment::cleared`].
impl Default for PaneEnvironment {
    fn default() -> Self {
        Self::cleared()
    }
}

impl PaneEnvironment {
    /// The app's variables with one of the platform's default names, see
    /// [`DEFAULT_ENVIRONMENT_NAMES`], and no others.
    ///
    /// On macOS and Linux the child also gets `TERM=xterm-256color`, which
    /// describes the pane. Excluding `TERM` leaves it out. On Windows `TERM` is
    /// not set.
    ///
    /// The app's own `TERM` never passes, even when it is allowed. Neither does
    /// a name that is empty or has `=`, such as the `=C:` in which Windows keeps
    /// the directory of a drive.
    #[must_use]
    pub const fn cleared() -> Self {
        Self {
            is_inherited: false,
            allowed_names: Vec::new(),
            allowed_prefixes: Vec::new(),
            excluded_names: Vec::new(),
            variables: Vec::new(),
        }
    }

    /// Everything the app has, except its own `TERM` and names such as `=C:`.
    /// Both are treated as in [`PaneEnvironment::cleared`], and so is the `TERM`
    /// the child gets.
    ///
    /// Secrets are included, so an app asks for it by name, and leaves
    /// variables out with [`PaneEnvironment::with_excluded_names`].
    #[must_use]
    pub const fn inherited() -> Self {
        let mut environment = Self::cleared();
        environment.is_inherited = true;
        environment
    }

    /// Lets more names through. Changes nothing when inherited.
    #[must_use]
    pub fn with_allowed_names<I>(mut self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.allowed_names.extend(names.into_iter().map(Into::into));
        self
    }

    /// Lets through every name that starts with one of these. An empty prefix
    /// is ignored. Changes nothing when inherited.
    #[must_use]
    pub fn with_allowed_prefixes<I>(mut self, prefixes: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.allowed_prefixes
            .extend(prefixes.into_iter().map(Into::into));
        self
    }

    /// Keeps these names out, even when they are allowed. A variable set with
    /// [`with_variable`](Self::with_variable) still passes, whichever was called
    /// first.
    ///
    /// Names compare exactly on macOS and Linux. On Windows case is ignored for
    /// ASCII letters only: there `É` and `é` are still two letters.
    #[must_use]
    pub fn with_excluded_names<I>(mut self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.excluded_names
            .extend(names.into_iter().map(Into::into));
        self
    }

    /// Sets a variable. Wins over everything else, and the last value given
    /// for a name wins.
    #[must_use]
    pub fn with_variable(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.variables.push((name.into(), value.into()));
        self
    }

    /// The child's variables when the app has `parent`. Pure, sorted by name.
    /// Pass the app's own environment, such as `std::env::vars_os()`.
    #[must_use]
    pub fn resolve<I>(&self, parent: I) -> Vec<(OsString, OsString)>
    where
        I: IntoIterator<Item = (OsString, OsString)>,
    {
        self.resolve_on(&defaults::CURRENT, parent)
    }

    fn resolve_on(
        &self,
        platform: &PlatformVariables,
        parent: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Vec<(OsString, OsString)> {
        let mut variables = VariableMap::new(platform.is_case_ignored);
        for (name, value) in parent {
            if self.lets_through(platform, &name) {
                variables.insert(name, value);
            }
        }
        if let Some(terminal_name) = platform.terminal_name
            && !self.is_excluded(platform, OsStr::new(TERMINAL_NAME_VARIABLE))
        {
            variables.insert(TERMINAL_NAME_VARIABLE.into(), terminal_name.into());
        }
        for (name, value) in &self.variables {
            variables.insert(name.clone(), value.clone());
        }
        variables.into_sorted()
    }

    fn lets_through(&self, platform: &PlatformVariables, name: &OsStr) -> bool {
        let is_case_ignored = platform.is_case_ignored;
        // Windows keeps the directory of each drive in names such as `=C:`.
        let is_ordinary = !name.is_empty() && !name.as_encoded_bytes().contains(&b'=');
        let is_terminal_name = is_same_name(name, TERMINAL_NAME_VARIABLE, is_case_ignored);
        is_ordinary
            && !is_terminal_name
            && !self.is_excluded(platform, name)
            && (self.is_inherited || self.is_allowed(platform, name))
    }

    fn is_excluded(&self, platform: &PlatformVariables, name: &OsStr) -> bool {
        self.excluded_names
            .iter()
            .any(|excluded| is_same_name(name, excluded, platform.is_case_ignored))
    }

    fn is_allowed(&self, platform: &PlatformVariables, name: &OsStr) -> bool {
        let is_case_ignored = platform.is_case_ignored;
        let is_named = platform
            .names
            .iter()
            .map(OsStr::new)
            .chain(self.allowed_names.iter().map(OsString::as_os_str))
            .any(|allowed| is_same_name(name, allowed, is_case_ignored));
        is_named
            || platform
                .prefixes
                .iter()
                .map(OsStr::new)
                .chain(self.allowed_prefixes.iter().map(OsString::as_os_str))
                .any(|prefix| has_prefix(name, prefix, is_case_ignored))
    }
}

/// Variables by name, one per name as the platform compares names.
struct VariableMap {
    is_case_ignored: bool,
    by_key: BTreeMap<OsString, (OsString, OsString)>,
}

impl VariableMap {
    const fn new(is_case_ignored: bool) -> Self {
        Self {
            is_case_ignored,
            by_key: BTreeMap::new(),
        }
    }

    fn insert(&mut self, name: OsString, value: OsString) {
        let key = if self.is_case_ignored {
            name.to_ascii_uppercase()
        } else {
            name.clone()
        };
        self.by_key.insert(key, (name, value));
    }

    fn into_sorted(self) -> Vec<(OsString, OsString)> {
        self.by_key.into_values().collect()
    }
}

fn is_same_name(name: &OsStr, other: impl AsRef<OsStr>, is_case_ignored: bool) -> bool {
    let other = other.as_ref();
    if is_case_ignored {
        name.eq_ignore_ascii_case(other)
    } else {
        name == other
    }
}

fn has_prefix(name: &OsStr, prefix: &OsStr, is_case_ignored: bool) -> bool {
    let prefix = prefix.as_encoded_bytes();
    if prefix.is_empty() {
        return false;
    }
    name.as_encoded_bytes()
        .get(..prefix.len())
        .is_some_and(|start| {
            if is_case_ignored {
                start.eq_ignore_ascii_case(prefix)
            } else {
                start == prefix
            }
        })
}

#[cfg(test)]
mod tests;
