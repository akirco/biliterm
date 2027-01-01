//! The data that comes back from the API and is written to the page cache.
//!
//! Nothing here knows which screen is showing. These types are the payloads
//! that [`Loaded`] carries, so they are all serializable.

mod card;
mod loaded;
mod message;
mod profile;
mod video;

pub use card::{Card, Folder, FollowUser};
pub use loaded::Loaded;
pub use message::{MessageLine, MessageThread, NoticeItem, Thread};
pub use profile::Profile;
pub use video::{VideoComment, VideoDetail, VideoPart};
