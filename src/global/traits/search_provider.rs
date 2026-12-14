use std::{
    error::Error,
    fmt::{Debug, Display},
    sync::Mutex,
};

use crate::global::common::{
    channel::Channel,
    hidden::{PopularItem, SearchItem},
    universal::Playlist,
    video::Video,
    CommonPlaylist, CommonVideo,
};
use dyn_clone::DynClone;

use crate::config::{MainConfig, Search, SearchProvider};

#[allow(unused_variables)]
pub trait SearchProviderTrait: DynClone + Send {
    fn supports_channel(&self) -> bool {
        false
    }
    fn channel(&self, id: &str) -> Result<Channel, Box<dyn Error>> {
        unimplemented!("channel not implemented")
    }

    fn supports_channel_videos(&self) -> bool {
        false
    }
    fn channel_videos(&self, id: &str) -> Result<Vec<CommonVideo>, Box<dyn Error>> {
        unimplemented!("channel_videos not implemented")
    }

    fn supports_channel_playlists(&self) -> bool {
        false
    }
    fn channel_playlists(&self, id: &str) -> Result<Vec<CommonPlaylist>, Box<dyn Error>> {
        unimplemented!("channel_playlists not implemented")
    }

    fn supports_trending(&self) -> bool {
        false
    }
    fn trending(&self) -> Result<Vec<CommonVideo>, Box<dyn Error>> {
        unimplemented!("trending not implemented")
    }

    fn supports_popular(&self) -> bool {
        false
    }
    fn popular(&self) -> Result<Vec<PopularItem>, Box<dyn Error>> {
        unimplemented!("popular not implemented")
    }

    fn supports_search(&self) -> bool {
        false
    }
    fn search(&self, filters: &Search) -> Result<Vec<SearchItem>, Box<dyn Error>> {
        unimplemented!("search not implemented")
    }

    fn supports_video(&self) -> bool {
        false
    }
    fn video(&self, id: &str) -> Result<Video, Box<dyn Error>> {
        unimplemented!("video not implemented")
    }

    fn supports_playlist(&self) -> bool {
        false
    }
    fn playlist(&self, id: &str) -> Result<Playlist, Box<dyn Error>> {
        unimplemented!("playlist not implemented")
    }

    /*
    fn supports_album(&self) -> bool {
        false
    }
    fn album(&self) -> Result {

    }
    */
}

dyn_clone::clone_trait_object!(SearchProviderTrait);

#[derive(Clone)]
pub struct SearchProviderWrapper {
    kind: SearchProvider,
    client: Box<dyn SearchProviderTrait>,
}

struct UnsupportedError(&'static str, SearchProvider);

impl Display for UnsupportedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Operation `{}` is not supported by {}",
            self.0,
            self.1.as_str()
        )
    }
}

impl Debug for UnsupportedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("{self}"))
    }
}

impl Error for UnsupportedError {}

static SEARCH_PROVIDER: Mutex<Option<SearchProviderWrapper>> = Mutex::new(None);

impl SearchProviderWrapper {
    pub fn init(config: &MainConfig) {
        let kind = config.search_provider;
        let client = kind.create(&config.invidious_instance);
        *SEARCH_PROVIDER
            .lock()
            .expect("search provider lock poisoned") = Some(Self { kind, client });
    }

    fn current() -> Self {
        SEARCH_PROVIDER
            .lock()
            .expect("search provider lock poisoned")
            .as_ref()
            .expect("search provider must be initialized before use")
            .clone()
    }

    pub fn channel(id: &str) -> Result<Channel, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_channel() {
            return Err(UnsupportedError("channel", kind).into());
        }
        client.channel(id)
    }

    pub fn channel_videos(id: &str) -> Result<Vec<CommonVideo>, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_channel_videos() {
            return Err(UnsupportedError("channel_videos", kind).into());
        }
        client.channel_videos(id)
    }

    pub fn channel_playlists(id: &str) -> Result<Vec<CommonPlaylist>, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_channel_playlists() {
            return Err(UnsupportedError("channel_playlists", kind).into());
        }
        client.channel_playlists(id)
    }

    pub fn trending() -> Result<Vec<CommonVideo>, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_trending() {
            return Err(UnsupportedError("trending", kind).into());
        }
        client.trending()
    }

    pub fn popular() -> Result<Vec<PopularItem>, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_popular() {
            return Err(UnsupportedError("popular", kind).into());
        }
        client.popular()
    }

    pub fn search(filters: &Search) -> Result<Vec<SearchItem>, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_search() {
            return Err(UnsupportedError("search", kind).into());
        }
        client.search(filters)
    }

    pub fn video(id: &str) -> Result<Video, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_video() {
            return Err(UnsupportedError("video", kind).into());
        }
        client.video(id)
    }

    pub fn playlist(id: &str) -> Result<Playlist, Box<dyn Error>> {
        let Self { kind, client } = Self::current();
        if !client.supports_playlist() {
            return Err(UnsupportedError("playlist", kind).into());
        }
        client.playlist(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{mpsc, Arc, Barrier},
        thread,
        time::Duration,
    };

    #[derive(Clone)]
    struct ConcurrentProvider(Arc<Barrier>);

    impl SearchProviderTrait for ConcurrentProvider {
        fn supports_channel_videos(&self) -> bool {
            true
        }

        fn channel_videos(&self, _id: &str) -> Result<Vec<CommonVideo>, Box<dyn Error>> {
            self.0.wait();
            Ok(Vec::new())
        }
    }

    #[test]
    fn channel_workers_can_use_the_provider_concurrently() {
        const WORKERS: usize = 12;
        *SEARCH_PROVIDER.lock().unwrap() = Some(SearchProviderWrapper {
            kind: MainConfig::default().search_provider,
            client: Box::new(ConcurrentProvider(Arc::new(Barrier::new(WORKERS)))),
        });

        let (tx, rx) = mpsc::channel();
        for _ in 0..WORKERS {
            let tx = tx.clone();
            thread::spawn(move || {
                let result = SearchProviderWrapper::channel_videos("test-channel");
                tx.send(result.is_ok()).unwrap();
            });
        }
        drop(tx);

        for _ in 0..WORKERS {
            assert!(rx
                .recv_timeout(Duration::from_secs(2))
                .expect("channel workers must reach the provider concurrently"));
        }
    }
}
