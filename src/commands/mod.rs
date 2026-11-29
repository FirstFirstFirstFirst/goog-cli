pub mod auth;
pub mod calendar;
mod context;
pub mod docs;
pub mod drive;
mod drive_folder_upload;
mod drive_location;
pub mod mail;
mod mail_mailbox;
mod mail_query_change;
mod mail_send;
pub mod sheets;
pub mod slides;

pub(crate) use context::CommandContext;

#[cfg(test)]
mod auth_tests;
#[cfg(test)]
mod calendar_tests;
#[cfg(test)]
mod docs_tests;
#[cfg(test)]
mod drive_location_tests;
#[cfg(test)]
mod drive_tests;
#[cfg(test)]
mod mail_mailbox_tests;
#[cfg(test)]
mod mail_query_change_tests;
#[cfg(test)]
mod mail_send_tests;
#[cfg(test)]
mod mail_tests;
#[cfg(test)]
mod sheets_tests;
#[cfg(test)]
mod slides_tests;
