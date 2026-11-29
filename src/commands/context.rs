use std::path::Path;

use crate::auth::config::Config;

/// The values every command runner needs to pick an account:
/// the loaded config, the account store, the `--account` override and
/// the runtime state path (`None` uses the default state file).
pub(crate) struct CommandContext<'a, S> {
    pub(crate) config: &'a Config,
    pub(crate) store: &'a S,
    pub(crate) account_override: Option<&'a str>,
    pub(crate) state_path: Option<&'a Path>,
}

impl<'a, S> CommandContext<'a, S> {
    pub(crate) fn new(
        config: &'a Config,
        store: &'a S,
        account_override: Option<&'a str>,
        state_path: Option<&'a Path>,
    ) -> Self {
        Self {
            config,
            store,
            account_override,
            state_path,
        }
    }
}

impl<S> Clone for CommandContext<'_, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for CommandContext<'_, S> {}
