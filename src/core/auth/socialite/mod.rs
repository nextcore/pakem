#[cfg(feature = "socialite")]
pub mod google;
pub mod manager;
pub mod provider;

#[cfg(feature = "socialite")]
pub use google::GoogleProvider;
pub use manager::SocialiteManager;
pub use provider::{SocialProvider, SocialUser};
