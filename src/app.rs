use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::stream;
use iced::animation::{Animation, Easing};
use iced::theme::Mode;
use iced::widget::{
    button, column, container, float, image, mouse_area, opaque, row, space, stack, text,
};
use iced::{
    Alignment, Element, Fill, Length, Subscription, Task, Theme, clipboard, keyboard, window,
};
use tokio_util::sync::CancellationToken;

use crate::domain::{
    AuthData, BrowseItem, DownloadRequest, DownloadStatus, HistoryEntry, HomePage, Language,
    QueueItem, ResourceKind, ResourceRef, SearchResults, Settings, ThemePreference, cover_url,
};
use crate::error::Failure;
use crate::i18n::t;
use crate::screen::{collection, downloads, home, login, settings};
use crate::service::auth::{AuthManager, DevicePoll, now_timestamp};
use crate::service::download::{DownloadEvent, item_download_stream};
use crate::service::storage::Storage;
use crate::service::tidal::TidalClient;
use crate::theme::{self, Colors, FONT_BOLD, FONT_SEMIBOLD};
use crate::widget::{Icon, icon, vcenter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Login,
    Home,
    Downloads,
    Collection,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Modal {
    Logout,
    ClearHistory,
}

#[allow(clippy::large_enum_variant)] // UI messages are short-lived
#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Screen),
    Login(login::LoginMessage),
    Home(home::HomeMessage),
    Downloads(downloads::DownloadsMessage),
    Collection(collection::CollectionMessage),
    Settings(settings::SettingsMessage),
    DownloadEvent { id: u64, event: DownloadEvent },
    CoverLoaded { url: String, bytes: Vec<u8> },
    CoverFailed(String),
    SystemThemeChanged(Mode),
    Tick,
    Escape,
    ModalDismiss,
    ModalConfirm,
    DismissNotice,
    Notice(String),
    LoggedIn,
    LoggedOut,
    OpenFailed,
    Noop,
}

struct ActiveDownload {
    id: u64,
    key: String,
    cancel: CancellationToken,
}

pub struct App {
    storage: Storage,
    auth: AuthManager,
    client: TidalClient,
    account: Option<AuthData>,
    settings: Settings,
    system_mode: Mode,
    screen: Screen,
    login: login::LoginState,
    home: home::HomeState,
    queue: Vec<QueueItem>,
    active: Option<ActiveDownload>,
    next_download_id: u64,
    history: Vec<HistoryEntry>,
    covers: HashMap<String, image::Handle>,
    cover_requested: HashSet<String>,
    settings_picking_folder: bool,
    modal: Option<Modal>,
    modal_anim: Animation<bool>,
    notice: Option<String>,
    now: Instant,
    clock: Instant,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let storage = Storage::discover();
        let settings = storage.load_settings();
        let http = reqwest::Client::builder()
            .user_agent(format!("Chimikaa/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let auth = AuthManager::new(storage.clone(), http.clone());
        let client = TidalClient::new(http, auth.clone());
        let account = auth.snapshot();
        let screen = if account.is_some() {
            Screen::Home
        } else {
            Screen::Login
        };

        let mut queue = storage.load_queue();
        for item in &mut queue {
            if matches!(item.status, DownloadStatus::Downloading { .. }) {
                item.status = DownloadStatus::Queued;
                item.current_track = None;
            }
        }
        let history = storage.load_history();
        let now = Instant::now();

        let mut app = Self {
            storage,
            auth,
            client,
            account,
            settings,
            system_mode: Mode::None,
            screen,
            login: login::LoginState::default(),
            home: home::HomeState::default(),
            queue,
            active: None,
            next_download_id: 0,
            history,
            covers: HashMap::new(),
            cover_requested: HashSet::new(),
            settings_picking_folder: false,
            modal: None,
            modal_anim: Animation::new(false)
                .easing(Easing::EaseOutCubic)
                .duration(Duration::from_millis(theme::MOTION_SLOW)),
            notice: None,
            now,
            clock: now,
        };

        let mut tasks = vec![iced::system::theme().map(Message::SystemThemeChanged)];
        if app.screen == Screen::Home {
            tasks.push(app.ensure_home_tab_loaded());
            tasks.push(app.start_next_download());
        }
        let mut cover_urls: Vec<String> = app
            .queue
            .iter()
            .filter_map(|item| item.cover_url.clone())
            .chain(
                app.history
                    .iter()
                    .filter_map(|entry| entry.cover_url.clone()),
            )
            .collect();
        cover_urls.sort();
        cover_urls.dedup();
        tasks.push(app.request_covers(cover_urls));
        (app, Task::batch(tasks))
    }

    pub fn title(&self) -> String {
        let language = self.settings.language;
        let page = match self.screen {
            Screen::Login => return "Chimikaa".into(),
            Screen::Home => t(language, "Beranda", "Home"),
            Screen::Downloads => t(language, "Unduhan", "Downloads"),
            Screen::Collection => t(language, "Koleksi", "Collection"),
            Screen::Settings => t(language, "Pengaturan", "Settings"),
        };
        format!("Chimikaa — {page}")
    }

    fn is_dark(&self) -> bool {
        match self.settings.theme {
            ThemePreference::Light => false,
            ThemePreference::Dark => true,
            ThemePreference::System => matches!(self.system_mode, Mode::Dark),
        }
    }

    pub fn theme(&self) -> Theme {
        theme::sage_theme(self.is_dark())
    }

    fn colors(&self) -> Colors {
        theme::colors(self.is_dark())
    }

    fn spinner_angle(&self) -> f32 {
        self.now.saturating_duration_since(self.clock).as_secs_f32() * 5.0
    }

    fn needs_frames(&self) -> bool {
        if self.modal_anim.is_animating(self.now) {
            return true;
        }
        match self.screen {
            Screen::Login => {
                !self.login.fallback
                    && (self.login.busy
                        || matches!(
                            self.login.device,
                            login::DeviceStage::Waiting {
                                expired: false,
                                denied: false,
                                ..
                            }
                        ))
            }
            Screen::Home => {
                self.home.is_loading()
                    || self
                        .queue
                        .iter()
                        .any(|item| matches!(item.status, DownloadStatus::Downloading { .. }))
            }
            Screen::Settings => self.settings_picking_folder,
            _ => false,
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            iced::system::theme_changes().map(Message::SystemThemeChanged),
            keyboard::listen().filter_map(|event| match event {
                keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    ..
                } => Some(Message::Escape),
                _ => None,
            }),
        ];
        if self.needs_frames() {
            subscriptions.push(window::frames().map(|_instant| Message::Tick));
        }
        Subscription::batch(subscriptions)
    }

    // ------------------------------------------------------------------ update

    pub fn update(&mut self, message: Message, now: Instant) -> Task<Message> {
        self.now = now;
        match message {
            Message::Navigate(screen) => {
                self.notice = None;
                self.screen = screen;
                if screen == Screen::Home {
                    return self.ensure_home_tab_loaded();
                }
                Task::none()
            }
            Message::Login(message) => self.update_login(message),
            Message::Home(message) => self.update_home(message),
            Message::Downloads(message) => self.update_downloads(message),
            Message::Collection(message) => self.update_collection(message),
            Message::Settings(message) => self.update_settings(message),
            Message::DownloadEvent { id, event } => self.on_download_event(id, event),
            Message::CoverLoaded { url, bytes } => {
                self.cover_requested.remove(&url);
                self.covers.insert(url, image::Handle::from_bytes(bytes));
                Task::none()
            }
            Message::CoverFailed(url) => {
                self.cover_requested.remove(&url);
                Task::none()
            }
            Message::SystemThemeChanged(mode) => {
                self.system_mode = mode;
                Task::none()
            }
            Message::Tick | Message::Noop => Task::none(),
            Message::Escape => {
                if self.modal.is_some() {
                    self.close_modal();
                } else if self.screen == Screen::Home {
                    if !self.home.details.is_empty() {
                        self.home.details.pop();
                    } else if self.home.search.is_some() {
                        self.home.search = None;
                        self.home.query.clear();
                    }
                }
                Task::none()
            }
            Message::ModalDismiss => {
                self.close_modal();
                Task::none()
            }
            Message::ModalConfirm => self.confirm_modal(),
            Message::DismissNotice => {
                self.notice = None;
                Task::none()
            }
            Message::Notice(text) => {
                self.notice = Some(text);
                Task::none()
            }
            Message::LoggedIn => self.after_login(),
            Message::LoggedOut => {
                self.account = None;
                self.screen = Screen::Login;
                self.login.reset();
                self.home.reset();
                self.modal = None;
                self.notice = None;
                self.home = home::HomeState::default();
                Task::none()
            }
            Message::OpenFailed => {
                self.notice = Some(
                    match self.settings.language {
                        Language::Indonesian => "Folder atau tautan tidak dapat dibuka.",
                        Language::English => "The folder or link could not be opened.",
                    }
                    .into(),
                );
                Task::none()
            }
        }
    }

    // ------------------------------------------------------------------- login

    fn update_login(&mut self, message: login::LoginMessage) -> Task<Message> {
        match message {
            login::LoginMessage::StartDevice => {
                self.login.error = None;
                self.login.busy = true;
                self.login.device = login::DeviceStage::Starting;
                let auth = self.auth.clone();
                Task::perform(
                    async move {
                        auth.start_device_login().await.map_err(|error| {
                            tracing::warn!("device login start failed: {error}");
                            error.failure()
                        })
                    },
                    |result| Message::Login(login::LoginMessage::DeviceStarted(result)),
                )
            }
            login::LoginMessage::DeviceStarted(result) => {
                self.login.busy = false;
                match result {
                    Ok(device) => {
                        self.login.error = None;
                        self.login.device = login::DeviceStage::Waiting {
                            device: device.clone(),
                            expired: false,
                            denied: false,
                        };
                        let auth = self.auth.clone();
                        let device_code = device.device_code.clone();
                        let interval = device.interval.max(2);
                        let expires_in = device.expires_in;
                        let stream = async_stream::stream! {
                            let deadline = now_timestamp() + expires_in as i64;
                            loop {
                                if now_timestamp() >= deadline {
                                    yield PollOutcome::Expired;
                                    break;
                                }
                                tokio::time::sleep(Duration::from_secs(interval)).await;
                                match auth.poll_device_login(&device_code).await {
                                    Ok(DevicePoll::Pending) => yield PollOutcome::Pending,
                                    Ok(DevicePoll::Expired) => {
                                        yield PollOutcome::Expired;
                                        break;
                                    }
                                    Ok(DevicePoll::Denied) => {
                                        yield PollOutcome::Denied;
                                        break;
                                    }
                                    Ok(DevicePoll::Success(_)) => {
                                        yield PollOutcome::Success;
                                        break;
                                    }
                                    Err(error) => {
                                        tracing::warn!("device login poll failed: {error}");
                                        yield PollOutcome::Error(error.failure());
                                        break;
                                    }
                                }
                            }
                        };
                        Task::run(stream, map_poll_outcome)
                    }
                    Err(failure) => {
                        self.login.device = login::DeviceStage::Idle;
                        self.login.error = Some(failure);
                        Task::none()
                    }
                }
            }
            login::LoginMessage::DevicePolled(status) => {
                match status {
                    login::PollStatus::Pending => {}
                    login::PollStatus::Expired => {
                        if let login::DeviceStage::Waiting { expired, .. } = &mut self.login.device
                        {
                            *expired = true;
                        }
                    }
                    login::PollStatus::Denied => {
                        if let login::DeviceStage::Waiting { denied, .. } = &mut self.login.device {
                            *denied = true;
                        }
                    }
                    login::PollStatus::Error(failure) => {
                        self.login.device = login::DeviceStage::Idle;
                        self.login.error = Some(failure);
                    }
                }
                Task::none()
            }
            login::LoginMessage::ShowFallback => {
                self.login.fallback = true;
                self.login.error = None;
                Task::none()
            }
            login::LoginMessage::ShowDevice => {
                self.login.fallback = false;
                self.login.error = None;
                Task::none()
            }
            login::LoginMessage::AccessChanged(value) => {
                self.login.access_token = value;
                self.login.error = None;
                Task::none()
            }
            login::LoginMessage::RefreshChanged(value) => {
                self.login.refresh_token = value;
                self.login.error = None;
                Task::none()
            }
            login::LoginMessage::ImportTokens => {
                if self.login.busy {
                    return Task::none();
                }
                self.login.busy = true;
                self.login.error = None;
                let auth = self.auth.clone();
                let access = self.login.access_token.clone();
                let refresh = self.login.refresh_token.clone();
                Task::perform(
                    async move {
                        auth.import_browser_tokens(&access, &refresh)
                            .await
                            .map(|_| ())
                            .map_err(|error| {
                                tracing::warn!("browser token import failed: {error}");
                                error.failure()
                            })
                    },
                    |result| Message::Login(login::LoginMessage::Imported(result)),
                )
            }
            login::LoginMessage::Imported(result) => {
                self.login.busy = false;
                match result {
                    Ok(()) => self.after_login(),
                    Err(failure) => {
                        self.login.error = Some(failure);
                        Task::none()
                    }
                }
            }
            login::LoginMessage::OpenVerification(url) => {
                Task::perform(async move { opener::open(url).is_ok() }, |ok| {
                    if ok {
                        Message::Noop
                    } else {
                        Message::OpenFailed
                    }
                })
            }
            login::LoginMessage::CopyLink(link) => {
                let notice = match self.settings.language {
                    Language::Indonesian => "Tautan verifikasi disalin.",
                    Language::English => "Verification link copied.",
                };
                Task::batch([
                    clipboard::write::<Message>(link),
                    Task::done(Message::Notice(notice.into())),
                ])
            }
        }
    }

    fn after_login(&mut self) -> Task<Message> {
        self.account = self.auth.snapshot();
        self.login.reset();
        self.home.reset();
        self.screen = Screen::Home;
        self.notice = None;
        let mut urls: Vec<String> = self
            .queue
            .iter()
            .filter_map(|item| item.cover_url.clone())
            .chain(
                self.history
                    .iter()
                    .filter_map(|entry| entry.cover_url.clone()),
            )
            .collect();
        urls.sort();
        urls.dedup();
        Task::batch([
            self.ensure_home_tab_loaded(),
            self.request_covers(urls),
            self.start_next_download(),
        ])
    }

    // -------------------------------------------------------------------- home

    fn update_home(&mut self, message: home::HomeMessage) -> Task<Message> {
        match message {
            home::HomeMessage::QueryChanged(value) => {
                self.home.query = value;
                Task::none()
            }
            home::HomeMessage::SubmitSearch => {
                let query = self.home.query.trim().to_owned();
                if query.is_empty() {
                    self.home.search = None;
                    return Task::none();
                }
                if let Some(resource) = ResourceRef::parse(&query) {
                    self.home.query.clear();
                    return self.open_resource(resource);
                }
                self.start_search(query)
            }
            home::HomeMessage::ClearSearch => {
                self.home.search = None;
                self.home.query.clear();
                Task::none()
            }
            home::HomeMessage::TabSelected(tab) => {
                self.home.tab = tab;
                self.home.search = None;
                self.home.details.clear();
                self.ensure_home_tab_loaded()
            }
            home::HomeMessage::QualitySelected(quality) => {
                self.settings.default_quality = quality;
                self.persist_settings()
            }
            home::HomeMessage::RetryTab => {
                let tab = self.home.tab;
                self.start_tab_load(tab)
            }
            home::HomeMessage::RetrySearch => {
                if let Some(search) = &self.home.search {
                    let query = search.query.clone();
                    self.start_search(query)
                } else {
                    Task::none()
                }
            }
            home::HomeMessage::RetryDetail => {
                let Some(detail) = self.home.details.last_mut() else {
                    return Task::none();
                };
                detail.content = home::Load::Loading;
                let resource = detail.resource.clone();
                self.fetch_detail(resource)
            }
            home::HomeMessage::Back => {
                self.home.details.pop();
                Task::none()
            }
            home::HomeMessage::OpenItem(item) => {
                let resource = item.resource_ref();
                self.open_resource(resource)
            }
            home::HomeMessage::OpenResource(resource) => self.open_resource(resource),
            home::HomeMessage::Download(request) => self.enqueue(request),
            home::HomeMessage::GoDownloads => {
                self.screen = Screen::Downloads;
                Task::none()
            }
            home::HomeMessage::TabLoaded { tab, result } => {
                let mut urls = Vec::new();
                if let Ok(data) = &result {
                    collect_tab_urls(data, &mut urls);
                }
                let failed_auth = matches!(&result, Err(Failure::Auth));
                self.home.apply_tab_data(tab, result);
                if failed_auth && self.handle_auth_failure(&Failure::Auth) {
                    return Task::none();
                }
                self.request_covers(urls)
            }
            home::HomeMessage::SearchLoaded(result) => {
                let mut urls = Vec::new();
                let failed_auth = matches!(&result, Err(Failure::Auth));
                match result {
                    Ok(results) => {
                        collect_search_urls(&results, &mut urls);
                        let sections = home::search_sections(&results, self.settings.language);
                        if let Some(search) = &mut self.home.search {
                            search.result = home::Load::Loaded(sections);
                        }
                    }
                    Err(failure) => {
                        if let Some(search) = &mut self.home.search {
                            search.result = home::Load::Failed(failure);
                        }
                    }
                }
                if failed_auth && self.handle_auth_failure(&Failure::Auth) {
                    return Task::none();
                }
                self.request_covers(urls)
            }
            home::HomeMessage::DetailLoaded { resource, result } => {
                let mut urls = Vec::new();
                let failed_auth = matches!(&result, Err(Failure::Auth));
                match result {
                    Ok(content) => {
                        collect_detail_urls(&content, &mut urls);
                        if let Some(detail) = self
                            .home
                            .details
                            .iter_mut()
                            .rev()
                            .find(|detail| detail.resource == resource)
                        {
                            detail.content = home::Load::Loaded(content);
                        }
                    }
                    Err(failure) => {
                        if let Some(detail) = self
                            .home
                            .details
                            .iter_mut()
                            .rev()
                            .find(|detail| detail.resource == resource)
                        {
                            detail.content = home::Load::Failed(failure);
                        }
                    }
                }
                if failed_auth && self.handle_auth_failure(&Failure::Auth) {
                    return Task::none();
                }
                self.request_covers(urls)
            }
        }
    }

    fn ensure_home_tab_loaded(&mut self) -> Task<Message> {
        if self.screen != Screen::Home || !self.auth.is_logged_in() {
            return Task::none();
        }
        if self.home.search.is_some() || !self.home.details.is_empty() {
            return Task::none();
        }
        let tab = self.home.tab;
        let idle = match tab {
            home::HomeTab::Trends => matches!(self.home.trends, home::Load::Idle),
            home::HomeTab::Mixes => matches!(self.home.mixes, home::Load::Idle),
            home::HomeTab::Playlists => matches!(self.home.playlists, home::Load::Idle),
            home::HomeTab::Favorites => matches!(self.home.favorites, home::Load::Idle),
        };
        if idle {
            self.start_tab_load(tab)
        } else {
            Task::none()
        }
    }

    fn start_tab_load(&mut self, tab: home::HomeTab) -> Task<Message> {
        match tab {
            home::HomeTab::Trends => self.home.trends = home::Load::Loading,
            home::HomeTab::Mixes => self.home.mixes = home::Load::Loading,
            home::HomeTab::Playlists => self.home.playlists = home::Load::Loading,
            home::HomeTab::Favorites => self.home.favorites = home::Load::Loading,
        }
        let client = self.client.clone();
        Task::perform(
            async move {
                let result = match tab {
                    home::HomeTab::Trends => client.home().await.map(home::TabData::Trends),
                    home::HomeTab::Mixes => client.my_mixes().await.map(home::TabData::Mixes),
                    home::HomeTab::Playlists => {
                        client.my_playlists().await.map(home::TabData::Playlists)
                    }
                    home::HomeTab::Favorites => {
                        client.favorites().await.map(home::TabData::Favorites)
                    }
                }
                .map_err(|error| {
                    tracing::warn!("tab {tab:?} load failed: {error}");
                    error.failure()
                });
                (tab, result)
            },
            |(tab, result)| Message::Home(home::HomeMessage::TabLoaded { tab, result }),
        )
    }

    fn start_search(&mut self, query: String) -> Task<Message> {
        let trimmed = query.trim().to_owned();
        self.home.search = Some(home::SearchState {
            query: trimmed.clone(),
            result: home::Load::Loading,
        });
        let client = self.client.clone();
        Task::perform(
            async move {
                client.search(&trimmed, 20, 0).await.map_err(|error| {
                    tracing::warn!("search failed: {error}");
                    error.failure()
                })
            },
            |result| Message::Home(home::HomeMessage::SearchLoaded(result)),
        )
    }

    fn open_resource(&mut self, resource: ResourceRef) -> Task<Message> {
        self.home.details.push(home::DetailState {
            resource: resource.clone(),
            content: home::Load::Loading,
        });
        self.fetch_detail(resource)
    }

    fn fetch_detail(&self, resource: ResourceRef) -> Task<Message> {
        let client = self.client.clone();
        Task::perform(
            async move {
                let result = match resource.kind {
                    ResourceKind::Album => client
                        .album(&resource.id)
                        .await
                        .map(home::DetailContent::Album),
                    ResourceKind::Artist => client
                        .artist(&resource.id)
                        .await
                        .map(home::DetailContent::Artist),
                    ResourceKind::Playlist => client
                        .playlist(&resource.id)
                        .await
                        .map(home::DetailContent::Playlist),
                    ResourceKind::Mix => {
                        client.mix(&resource.id).await.map(home::DetailContent::Mix)
                    }
                    ResourceKind::Track => {
                        async {
                            let resolved = client
                                .resolve_tracks(ResourceKind::Track, &resource.id)
                                .await?;
                            let track = resolved.tracks.into_iter().next().ok_or_else(|| {
                                crate::error::AppError::Other("track not found".into())
                            })?;
                            Ok(home::DetailContent::Track {
                                track,
                                album: resolved.album.unwrap_or_default(),
                            })
                        }
                        .await
                    }
                }
                .map_err(|error| {
                    tracing::warn!("load detail {} failed: {error}", resource);
                    error.failure()
                });
                (resource, result)
            },
            |(resource, result)| {
                Message::Home(home::HomeMessage::DetailLoaded { resource, result })
            },
        )
    }

    // --------------------------------------------------------------- downloads

    fn enqueue(&mut self, request: DownloadRequest) -> Task<Message> {
        let key = request.resource.key();
        if self
            .queue
            .iter()
            .any(|item| item.key == key && item.status.is_active())
        {
            let message = match self.settings.language {
                Language::Indonesian => "Item ini sudah ada di antrean.",
                Language::English => "This item is already queued.",
            };
            self.notice = Some(message.into());
            return Task::none();
        }
        self.notice = None;
        self.queue.retain(|item| item.key != key);
        let item =
            QueueItem::from_request(&request, self.settings.default_quality, now_timestamp());
        let cover_url = item.cover_url.clone();
        self.queue.push(item);
        Task::batch([
            self.persist_queue(),
            self.request_covers(cover_url.into_iter().collect()),
            self.start_next_download(),
        ])
    }

    fn start_next_download(&mut self) -> Task<Message> {
        if self.active.is_some() || self.screen == Screen::Login || !self.auth.is_logged_in() {
            return Task::none();
        }
        let Some(position) = self
            .queue
            .iter()
            .position(|item| matches!(item.status, DownloadStatus::Queued))
        else {
            return Task::none();
        };
        let item = {
            let item = &mut self.queue[position];
            item.status = DownloadStatus::Downloading { progress: 0.0 };
            item.done_tracks = 0;
            item.total_tracks = 0;
            item.current_track = None;
            item.failure = None;
            item.failed_tracks = 0;
            item.actual_quality = None;
            item.path = None;
            item.clone()
        };

        self.next_download_id += 1;
        let id = self.next_download_id;
        let cancel = CancellationToken::new();
        self.active = Some(ActiveDownload {
            id,
            key: item.key.clone(),
            cancel: cancel.clone(),
        });
        let stream = item_download_stream(self.client.clone(), self.settings.clone(), item, cancel);
        Task::run(stream, move |event| Message::DownloadEvent { id, event })
    }

    fn on_download_event(&mut self, id: u64, event: DownloadEvent) -> Task<Message> {
        let Some(active) = &self.active else {
            return Task::none();
        };
        if active.id != id {
            return Task::none();
        }
        let key = active.key.clone();

        match event {
            DownloadEvent::Total { total_tracks } => {
                if let Some(item) = self.queue.iter_mut().find(|item| {
                    item.key == key && matches!(item.status, DownloadStatus::Downloading { .. })
                }) {
                    item.total_tracks = total_tracks;
                }
                Task::none()
            }
            DownloadEvent::Progress {
                progress,
                done_tracks,
                total_tracks,
                current_track,
                actual_quality,
            } => {
                if let Some(item) = self.queue.iter_mut().find(|item| {
                    item.key == key && matches!(item.status, DownloadStatus::Downloading { .. })
                }) {
                    item.status = DownloadStatus::Downloading { progress };
                    item.done_tracks = done_tracks;
                    item.total_tracks = total_tracks;
                    item.current_track = current_track;
                    if actual_quality.is_some() {
                        item.actual_quality = actual_quality;
                    }
                }
                Task::none()
            }
            DownloadEvent::Completed(report) => {
                let Some(active) = self.active.take() else {
                    return Task::none();
                };
                let _ = active;
                let index = self.queue.iter().position(|item| {
                    item.key == key && matches!(item.status, DownloadStatus::Downloading { .. })
                });
                let mut queue_changed = false;
                let mut history_changed = false;
                let mut auth_failed = false;

                if let Some(index) = index {
                    queue_changed = true;
                    let failure = report.failure.clone();
                    if matches!(failure, Some(Failure::Cancelled)) {
                        self.queue.remove(index);
                    } else {
                        let success = failure.is_none();
                        let some_progress = report.done_tracks + report.skipped_tracks > 0;
                        let snapshot = {
                            let item = &mut self.queue[index];
                            item.path = report.path.clone();
                            item.total_tracks = report.total_tracks;
                            item.done_tracks = report.done_tracks + report.skipped_tracks;
                            item.failed_tracks = report.failed_tracks;
                            item.current_track = None;
                            if report.actual_quality.is_some() {
                                item.actual_quality = report.actual_quality;
                            }
                            if success {
                                item.status = DownloadStatus::Done;
                                item.failure = None;
                            } else {
                                item.status = DownloadStatus::Failed;
                                item.failure = failure.clone();
                            }
                            item.clone()
                        };
                        if success || some_progress {
                            self.record_history(&snapshot);
                            history_changed = true;
                        }
                        if matches!(failure, Some(Failure::Auth)) {
                            auth_failed = true;
                        }
                    }
                }

                if auth_failed {
                    self.handle_auth_failure(&Failure::Auth);
                }

                let mut tasks = Vec::new();
                if queue_changed {
                    tasks.push(self.persist_queue());
                }
                if history_changed {
                    tasks.push(self.persist_history());
                }
                if !auth_failed {
                    tasks.push(self.start_next_download());
                }
                Task::batch(tasks)
            }
        }
    }

    fn record_history(&mut self, item: &QueueItem) {
        let entry = item.history_entry(now_timestamp());
        self.history.retain(|existing| existing.key != entry.key);
        self.history.insert(0, entry);
        self.history.truncate(500);
    }

    fn update_downloads(&mut self, message: downloads::DownloadsMessage) -> Task<Message> {
        match message {
            downloads::DownloadsMessage::CancelOrRemove(key) => {
                if let Some(active) = &self.active
                    && active.key == key
                {
                    active.cancel.cancel();
                }
                self.queue.retain(|item| item.key != key);
                self.persist_queue()
            }
            downloads::DownloadsMessage::Retry(key) => {
                if self.active.is_some() {
                    if let Some(item) = self.queue.iter_mut().find(|item| {
                        item.key == key && matches!(item.status, DownloadStatus::Failed)
                    }) {
                        item.status = DownloadStatus::Queued;
                        item.failure = None;
                        item.failed_tracks = 0;
                        item.done_tracks = 0;
                        item.total_tracks = 0;
                        item.current_track = None;
                    }
                    return self.persist_queue();
                }
                if let Some(item) = self
                    .queue
                    .iter_mut()
                    .find(|item| item.key == key && matches!(item.status, DownloadStatus::Failed))
                {
                    item.status = DownloadStatus::Queued;
                    item.failure = None;
                    item.failed_tracks = 0;
                    item.done_tracks = 0;
                    item.total_tracks = 0;
                    item.current_track = None;
                }
                Task::batch([self.persist_queue(), self.start_next_download()])
            }
            downloads::DownloadsMessage::OpenFolder(path) => open_path(path),
            downloads::DownloadsMessage::ClearFinished => {
                self.queue.retain(|item| item.status.is_active());
                self.persist_queue()
            }
            downloads::DownloadsMessage::GoHome => {
                self.screen = Screen::Home;
                self.ensure_home_tab_loaded()
            }
        }
    }

    // -------------------------------------------------------------- collection

    fn update_collection(&mut self, message: collection::CollectionMessage) -> Task<Message> {
        match message {
            collection::CollectionMessage::OpenFolder(path) => open_path(path),
            collection::CollectionMessage::ClearHistory => {
                self.open_modal(Modal::ClearHistory);
                Task::none()
            }
            collection::CollectionMessage::GoHome => {
                self.screen = Screen::Home;
                self.ensure_home_tab_loaded()
            }
        }
    }

    // ---------------------------------------------------------------- settings

    fn update_settings(&mut self, message: settings::SettingsMessage) -> Task<Message> {
        match message {
            settings::SettingsMessage::PickFolder => {
                if self.settings_picking_folder {
                    return Task::none();
                }
                self.settings_picking_folder = true;
                let title = match self.settings.language {
                    Language::Indonesian => "Pilih folder unduhan",
                    Language::English => "Choose download folder",
                };
                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title(title)
                            .pick_folder()
                            .await
                            .map(|handle| handle.path().to_path_buf())
                    },
                    |folder| Message::Settings(settings::SettingsMessage::FolderPicked(folder)),
                )
            }
            settings::SettingsMessage::FolderPicked(folder) => {
                self.settings_picking_folder = false;
                if let Some(folder) = folder {
                    self.settings.download_dir = folder;
                    return self.persist_settings();
                }
                Task::none()
            }
            settings::SettingsMessage::OpenFolder => open_path(self.settings.download_dir.clone()),
            settings::SettingsMessage::QualitySelected(quality) => {
                self.settings.default_quality = quality;
                self.persist_settings()
            }
            settings::SettingsMessage::SaveCoverToggled(value) => {
                self.settings.save_cover = value;
                self.persist_settings()
            }
            settings::SettingsMessage::EmbedLyricsToggled(value) => {
                self.settings.embed_lyrics = value;
                self.persist_settings()
            }
            settings::SettingsMessage::ThemeSelected(theme) => {
                self.settings.theme = theme;
                self.persist_settings()
            }
            settings::SettingsMessage::LanguageSelected(language) => {
                self.settings.language = language;
                self.persist_settings()
            }
            settings::SettingsMessage::LogoutPressed => {
                self.open_modal(Modal::Logout);
                Task::none()
            }
        }
    }

    // ------------------------------------------------------------------- modal

    fn open_modal(&mut self, modal: Modal) {
        self.modal = Some(modal);
        self.modal_anim.go_mut(true, self.now);
    }

    fn close_modal(&mut self) {
        self.modal = None;
        self.modal_anim.go_mut(false, self.now);
    }

    fn confirm_modal(&mut self) -> Task<Message> {
        let Some(modal) = self.modal.take() else {
            return Task::none();
        };
        self.modal_anim.go_mut(false, self.now);
        match modal {
            Modal::ClearHistory => {
                self.history.clear();
                self.persist_history()
            }
            Modal::Logout => {
                if let Some(active) = self.active.take() {
                    active.cancel.cancel();
                }
                for item in &mut self.queue {
                    if matches!(item.status, DownloadStatus::Downloading { .. }) {
                        item.status = DownloadStatus::Queued;
                        item.current_track = None;
                    }
                }
                let auth = self.auth.clone();
                Task::batch([
                    self.persist_queue(),
                    Task::perform(
                        async move {
                            if let Err(error) = auth.logout().await {
                                tracing::warn!("logout failed: {error}");
                            }
                        },
                        |_| Message::LoggedOut,
                    ),
                ])
            }
        }
    }

    // ---------------------------------------------------------------- helpers

    fn handle_auth_failure(&mut self, failure: &Failure) -> bool {
        if !matches!(failure, Failure::Auth) {
            return false;
        }
        if let Some(active) = self.active.take() {
            active.cancel.cancel();
        }
        for item in &mut self.queue {
            if matches!(item.status, DownloadStatus::Downloading { .. }) {
                item.status = DownloadStatus::Queued;
                item.current_track = None;
            }
        }
        self.screen = Screen::Login;
        self.login.reset();
        self.login.error = Some(Failure::Auth);
        self.home.reset();
        self.modal = None;
        true
    }

    fn request_covers(&mut self, urls: Vec<String>) -> Task<Message> {
        let mut fresh = Vec::new();
        for url in urls {
            if url.trim().is_empty() || self.covers.contains_key(&url) {
                continue;
            }
            if self.cover_requested.insert(url.clone()) {
                fresh.push(url);
            }
        }
        if fresh.is_empty() {
            return Task::none();
        }
        let client = self.client.clone();
        let stream = stream::iter(fresh)
            .map(move |url| {
                let client = client.clone();
                async move {
                    let result = client.fetch_image(&url).await;
                    (url, result)
                }
            })
            .buffer_unordered(6);
        Task::run(stream, |(url, result)| match result {
            Ok(bytes) => Message::CoverLoaded { url, bytes },
            Err(_) => Message::CoverFailed(url),
        })
    }

    fn persist_queue(&self) -> Task<Message> {
        let storage = self.storage.clone();
        let queue = self.queue.clone();
        Task::perform(
            async move {
                let _ = tokio::task::spawn_blocking(move || storage.save_queue(&queue)).await;
            },
            |_| Message::Noop,
        )
    }

    fn persist_history(&self) -> Task<Message> {
        let storage = self.storage.clone();
        let history = self.history.clone();
        Task::perform(
            async move {
                let _ = tokio::task::spawn_blocking(move || storage.save_history(&history)).await;
            },
            |_| Message::Noop,
        )
    }

    fn persist_settings(&self) -> Task<Message> {
        let storage = self.storage.clone();
        let settings = self.settings.clone();
        Task::perform(
            async move {
                let _ = tokio::task::spawn_blocking(move || storage.save_settings(&settings)).await;
            },
            |_| Message::Noop,
        )
    }

    // -------------------------------------------------------------------- view

    pub fn view(&self) -> Element<'_, Message> {
        let colors = self.colors();
        let language = self.settings.language;
        let angle = self.spinner_angle();

        if self.screen == Screen::Login {
            return login::view(&self.login, language, colors, angle).map(Message::Login);
        }

        let sidebar = self.sidebar(colors);
        let divider = container(space())
            .width(1.0)
            .height(Fill)
            .style(move |_theme| iced::widget::container::Style {
                background: Some(colors.border.into()),
                ..Default::default()
            });

        let screen_content: Element<'_, Message> = match self.screen {
            Screen::Home => {
                let ctx = home::ViewCtx {
                    language,
                    colors,
                    covers: &self.covers,
                    queue: &self.queue,
                    quality: self.settings.default_quality,
                    spinner_angle: angle,
                };
                home::view(&self.home, &ctx).map(Message::Home)
            }
            Screen::Downloads => {
                let ctx = downloads::ViewCtx {
                    language,
                    colors,
                    covers: &self.covers,
                };
                downloads::view(&self.queue, &ctx).map(Message::Downloads)
            }
            Screen::Collection => {
                let ctx = collection::ViewCtx {
                    language,
                    colors,
                    covers: &self.covers,
                };
                collection::view(&self.history, &ctx).map(Message::Collection)
            }
            Screen::Settings => settings::view(
                &self.settings,
                self.account.as_ref(),
                self.settings_picking_folder,
                colors,
                angle,
            )
            .map(Message::Settings),
            Screen::Login => unreachable!(),
        };

        let mut right = column![].width(Fill).height(Fill);
        if let Some(notice) = &self.notice {
            right = right.push(self.notice_banner(notice, colors));
        }
        right = right.push(screen_content);

        let base: Element<'_, Message> = row![sidebar, divider, right]
            .width(Fill)
            .height(Fill)
            .into();

        if let Some(modal) = &self.modal {
            let progress = self.modal_anim.interpolate(0.0, 1.0, self.now);
            modal_overlay(base, modal, progress, colors, language)
        } else {
            base
        }
    }

    fn sidebar(&self, colors: Colors) -> Element<'_, Message> {
        let c = colors;
        let language = self.settings.language;
        let active_count = self
            .queue
            .iter()
            .filter(|item| item.status.is_active())
            .count();

        let mark = iced::widget::svg(iced::widget::svg::Handle::from_memory(
            &include_bytes!("../assets/chimikaa.svg")[..],
        ))
        .width(30.0)
        .height(30.0);

        let brand = row![
            mark,
            text("Chimikaa")
                .size(theme::FONT_SIZE_SUBTITLE)
                .font(FONT_BOLD)
                .color(c.text),
        ]
        .spacing(theme::SPACE_8)
        .align_y(Alignment::Center);

        let items = [
            (
                Screen::Home,
                Icon::House,
                t(language, "Beranda", "Home"),
                None,
            ),
            (
                Screen::Downloads,
                Icon::Download,
                t(language, "Unduhan", "Downloads"),
                (active_count > 0).then_some(active_count),
            ),
            (
                Screen::Collection,
                Icon::Library,
                t(language, "Koleksi", "Collection"),
                None,
            ),
            (
                Screen::Settings,
                Icon::Settings,
                t(language, "Pengaturan", "Settings"),
                None,
            ),
        ];

        let mut nav = column![].spacing(theme::SPACE_4).width(Fill);
        for (screen, icon_kind, label, badge) in items {
            nav = nav.push(nav_item(
                c,
                icon_kind,
                label,
                self.screen == screen,
                badge,
                Message::Navigate(screen),
            ));
        }

        let account_block: Element<'_, Message> = match &self.account {
            Some(account) => {
                let name = account
                    .display_name
                    .clone()
                    .or_else(|| account.email.clone())
                    .unwrap_or_else(|| account.user_id.clone());
                let initial = name
                    .trim()
                    .chars()
                    .next()
                    .map(|character| character.to_uppercase().collect::<String>())
                    .unwrap_or_else(|| "T".into());
                let avatar = container(
                    text(initial)
                        .size(theme::FONT_SIZE_CAPTION)
                        .font(FONT_SEMIBOLD)
                        .color(c.accent),
                )
                .width(32.0)
                .height(32.0)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_theme| iced::widget::container::Style {
                    background: Some(c.accent_soft.into()),
                    border: iced::Border {
                        radius: 16.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

                row![
                    avatar,
                    column![
                        text(name)
                            .size(theme::FONT_SIZE_CAPTION)
                            .font(FONT_SEMIBOLD)
                            .color(c.text)
                            .width(Fill),
                        text(format!("Tidal · {}", account.country_code))
                            .size(12.0)
                            .color(c.text_muted),
                    ]
                    .spacing(2.0)
                    .width(Fill),
                ]
                .spacing(theme::SPACE_8)
                .align_y(Alignment::Center)
                .width(Fill)
                .into()
            }
            None => text("Tidal")
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted)
                .into(),
        };

        let inner = column![
            brand,
            space().height(theme::SPACE_16),
            nav,
            space().height(Fill),
            account_block,
        ]
        .width(Fill)
        .height(Fill);

        container(inner)
            .width(Length::Fixed(theme::SIDEBAR_WIDTH))
            .height(Fill)
            .padding(theme::SPACE_16)
            .style(move |_theme| theme::sidebar(c))
            .into()
    }

    fn notice_banner<'a>(&'a self, notice: &'a str, colors: Colors) -> Element<'a, Message> {
        let c = colors;
        container(
            row![
                icon(Icon::Info, 16.0, c.accent),
                text(notice)
                    .size(theme::FONT_SIZE_CAPTION)
                    .color(c.text)
                    .width(Fill),
                button(icon(Icon::X, 14.0, c.text_muted))
                    .on_press(Message::DismissNotice)
                    .padding(4.0)
                    .style(move |_theme, status| theme::ghost_button(c, status)),
            ]
            .spacing(theme::SPACE_8)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .width(Fill)
        .padding([theme::SPACE_8, theme::SPACE_12])
        .style(move |_theme| iced::widget::container::Style {
            background: Some(c.accent_soft.into()),
            border: iced::Border {
                color: theme::with_alpha(c.accent, 0.28),
                width: 1.0,
                radius: theme::RADIUS_CONTROL.into(),
            },
            ..Default::default()
        })
        .into()
    }
}

// --------------------------------------------------------------------------
// Poll helper

enum PollOutcome {
    Pending,
    Expired,
    Denied,
    Error(Failure),
    Success,
}

fn map_poll_outcome(outcome: PollOutcome) -> Message {
    match outcome {
        PollOutcome::Pending => Message::Login(login::LoginMessage::DevicePolled(
            login::PollStatus::Pending,
        )),
        PollOutcome::Expired => Message::Login(login::LoginMessage::DevicePolled(
            login::PollStatus::Expired,
        )),
        PollOutcome::Denied => {
            Message::Login(login::LoginMessage::DevicePolled(login::PollStatus::Denied))
        }
        PollOutcome::Error(failure) => Message::Login(login::LoginMessage::DevicePolled(
            login::PollStatus::Error(failure),
        )),
        PollOutcome::Success => Message::LoggedIn,
    }
}

// --------------------------------------------------------------------------
// Modal overlay

fn modal_overlay<'a>(
    base: Element<'a, Message>,
    modal: &'a Modal,
    progress: f32,
    colors: Colors,
    language: Language,
) -> Element<'a, Message> {
    let c = colors;
    let (title, body, confirm_label): (&'static str, &'static str, &'static str) = match modal {
        Modal::Logout => (
            t(language, "Keluar dari Tidal?", "Sign out of Tidal?"),
            t(
                language,
                "Kamu perlu masuk lagi untuk mengunduh. Antrean yang belum selesai akan dijeda.",
                "You will need to sign in again to download. Pending queue items will be paused.",
            ),
            t(language, "Keluar", "Sign out"),
        ),
        Modal::ClearHistory => (
            t(
                language,
                "Hapus riwayat unduhan?",
                "Clear download history?",
            ),
            t(
                language,
                "File musik di folder unduhan tidak ikut terhapus.",
                "Music files in your download folder are not deleted.",
            ),
            t(language, "Hapus riwayat", "Clear history"),
        ),
    };

    let card_content = column![
        text(title)
            .size(theme::FONT_SIZE_SUBTITLE)
            .font(FONT_SEMIBOLD)
            .color(c.text),
        text(body)
            .size(theme::FONT_SIZE_BODY)
            .color(c.text_muted)
            .width(Fill),
        space().height(theme::SPACE_8),
        row![
            button(vcenter(
                text(t(language, "Batal", "Cancel"))
                    .size(theme::FONT_SIZE_BODY)
                    .font(FONT_SEMIBOLD),
            ))
            .on_press(Message::ModalDismiss)
            .height(theme::CONTROL_HEIGHT)
            .padding([0.0, 16.0])
            .style(move |_theme, status| theme::secondary_button(c, status)),
            button(vcenter(
                text(confirm_label)
                    .size(theme::FONT_SIZE_BODY)
                    .font(FONT_SEMIBOLD),
            ))
            .on_press(Message::ModalConfirm)
            .height(theme::CONTROL_HEIGHT)
            .padding([0.0, 16.0])
            .style(move |_theme, status| theme::danger_button(c, status)),
        ]
        .spacing(theme::SPACE_8)
        .align_y(Alignment::Center),
    ]
    .spacing(theme::SPACE_12)
    .width(Fill);

    let card = container(card_content)
        .width(Length::Fixed(420.0))
        .padding(theme::SPACE_24)
        .style(move |_theme| theme::modal_card(c));

    let scale = 1.0 + 0.03 * (1.0 - progress.clamp(0.0, 1.0));
    let scaled_card = float(opaque(card)).scale(scale);

    let overlay = container(scaled_card)
        .width(Fill)
        .height(Fill)
        .center(Fill)
        .style(move |_theme| theme::backdrop(c, progress.clamp(0.0, 1.0)));

    let layer = opaque(mouse_area(overlay).on_press(Message::ModalDismiss));

    stack![base, layer].into()
}

fn nav_item<'a>(
    colors: Colors,
    icon_kind: Icon,
    label: &'a str,
    active: bool,
    badge: Option<usize>,
    message: Message,
) -> Element<'a, Message> {
    let c = colors;
    let icon_color = if active { c.accent } else { c.text_muted };
    let mut content = row![
        icon(icon_kind, 18.0, icon_color),
        text(label)
            .size(theme::FONT_SIZE_BODY)
            .font(if active {
                FONT_SEMIBOLD
            } else {
                theme::FONT_REGULAR
            })
            .color(if active { c.accent } else { c.text_muted })
            .width(Fill),
    ]
    .spacing(theme::SPACE_12)
    .align_y(Alignment::Center)
    .width(Fill);
    if let Some(count) = badge {
        content = content.push(
            text(count.to_string())
                .size(theme::FONT_SIZE_CAPTION)
                .font(FONT_SEMIBOLD)
                .color(c.accent),
        );
    }

    button(vcenter(content))
        .on_press(message)
        .width(Fill)
        .height(theme::CONTROL_HEIGHT)
        .padding([0.0, 12.0])
        .style(move |_theme, status| {
            let mut style = theme::ghost_button(c, status);
            if active {
                style.background = Some(c.accent_soft.into());
                style.text_color = c.accent;
            }
            style
        })
        .into()
}

fn open_path(path: PathBuf) -> Task<Message> {
    Task::perform(async move { opener::open(path).is_ok() }, |ok| {
        if ok {
            Message::Noop
        } else {
            Message::OpenFailed
        }
    })
}

// --------------------------------------------------------------------------
// Cover URL collection

fn collect_tab_urls(data: &home::TabData, out: &mut Vec<String>) {
    match data {
        home::TabData::Trends(page)
        | home::TabData::Mixes(page)
        | home::TabData::Favorites(page) => collect_page_urls(page, out),
        home::TabData::Playlists(section) => collect_item_urls(&section.items, out),
    }
}

fn collect_page_urls(page: &HomePage, out: &mut Vec<String>) {
    for section in &page.sections {
        collect_item_urls(&section.items, out);
    }
}

fn collect_item_urls(items: &[BrowseItem], out: &mut Vec<String>) {
    for item in items {
        if let Some(url) = item.cover_url(320) {
            out.push(url);
        }
    }
}

fn collect_search_urls(results: &SearchResults, out: &mut Vec<String>) {
    for album in &results.albums.items {
        if let Some(url) = album.cover.as_deref().and_then(|id| cover_url(id, 320)) {
            out.push(url);
        }
    }
    for artist in &results.artists.items {
        if let Some(url) = artist.picture.as_deref().and_then(|id| cover_url(id, 320)) {
            out.push(url);
        }
    }
    for track in &results.tracks.items {
        if let Some(url) = track
            .album
            .cover
            .as_deref()
            .and_then(|id| cover_url(id, 320))
        {
            out.push(url);
        }
    }
    for playlist in &results.playlists.items {
        if let Some(url) = playlist
            .square_image
            .as_deref()
            .or(playlist.image.as_deref())
            .and_then(|id| cover_url(id, 320))
        {
            out.push(url);
        }
    }
}

fn collect_detail_urls(content: &home::DetailContent, out: &mut Vec<String>) {
    match content {
        home::DetailContent::Album(detail) => {
            if let Some(cover) = detail.album.cover.as_deref() {
                if let Some(url) = cover_url(cover, 750) {
                    out.push(url);
                }
                if let Some(url) = cover_url(cover, 320) {
                    out.push(url);
                }
            }
            for track in &detail.tracks {
                if let Some(url) = track
                    .album
                    .cover
                    .as_deref()
                    .or(detail.album.cover.as_deref())
                    .and_then(|id| cover_url(id, 320))
                {
                    out.push(url);
                }
            }
        }
        home::DetailContent::Artist(detail) => {
            if let Some(url) = detail
                .artist
                .picture
                .as_deref()
                .and_then(|id| cover_url(id, 750))
            {
                out.push(url);
            }
            for album in detail.albums.iter().chain(detail.singles.iter()) {
                if let Some(url) = album.cover.as_deref().and_then(|id| cover_url(id, 320)) {
                    out.push(url);
                }
            }
        }
        home::DetailContent::Playlist(detail) => {
            if let Some(url) = detail
                .playlist
                .square_image
                .as_deref()
                .or(detail.playlist.image.as_deref())
                .and_then(|id| cover_url(id, 750))
            {
                out.push(url);
            }
            for track in &detail.tracks {
                if let Some(url) = track
                    .album
                    .cover
                    .as_deref()
                    .and_then(|id| cover_url(id, 320))
                {
                    out.push(url);
                }
            }
        }
        home::DetailContent::Mix(detail) => {
            if let Some(url) = detail
                .mix
                .images
                .url_for(750)
                .or_else(|| detail.mix.detail_images.url_for(750))
            {
                out.push(url);
            }
            for track in &detail.tracks {
                if let Some(url) = track
                    .album
                    .cover
                    .as_deref()
                    .and_then(|id| cover_url(id, 320))
                {
                    out.push(url);
                }
            }
        }
        home::DetailContent::Track { track, album } => {
            if let Some(cover) = album.cover.as_deref().or(track.album.cover.as_deref()) {
                if let Some(url) = cover_url(cover, 750) {
                    out.push(url);
                }
                if let Some(url) = cover_url(cover, 320) {
                    out.push(url);
                }
            }
        }
    }
}
