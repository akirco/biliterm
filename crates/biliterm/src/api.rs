//! The provider surface the controller uses, gathered from the pieces that
//! now live in separate crates.

pub(crate) use crate::registry::Providers;
pub(crate) use biliterm_bili::BiliProvider;
pub(crate) use biliterm_core::provider::{ApiError, ApiFuture, LoginPoll, Provider, VideoPayload};
