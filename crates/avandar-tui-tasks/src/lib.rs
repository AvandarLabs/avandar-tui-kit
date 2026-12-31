//! Background work for terminal apps, on plain threads.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod cancel;
pub mod error;

pub use cancel::CancelToken;
pub use error::TaskError;
