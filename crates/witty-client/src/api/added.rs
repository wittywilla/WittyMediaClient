//! What the app asks for to add to Home, to a library's page and to a title's: see [`crate::front`],
//! [`crate::shelves`] and [`crate::titles`]. A thing that can't be had is left out, and never keeps the page waiting.

use bytes::Bytes;
use witty_client_api::types::{
    ArtKind, BrowseFilters, BrowseOrder, BrowseTitles, BrowseTitlesQuery, EditorResult, FieldRevert, FieldValue, GetBrowseFiltersQuery,
    GetMatchQueueQuery, GetWatchOffersQuery, Library, ListTitleArtworkQuery, MatchPreview, MatchPreviewInput, ModuleAction,
    ModuleActionOn, PreviewArtworkQuery, RefreshInput, Role, ScanMode, ScanOutcome, ScanRequest, TitleEdit, UndoInput,
};

use super::Api;
use crate::{front, shelves, titles};

/// The largest picture the server takes for a title.
pub const PICTURE: u64 = 20 * 1024 * 1024;

fn kind_of(kind: &str) -> ArtKind {
    match kind {
        "backdrop" => ArtKind::Backdrop,
        "banner" => ArtKind::Banner,
        "logo" => ArtKind::Logo,
        _ => ArtKind::Poster,
    }
}

fn picture_type(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => return None,
    })
}

impl Api {
    /// What this account may do with a title. A role that isn't known may nothing.
    pub fn may(&self) -> titles::May {
        titles::May { keep: matches!(self.role, Some(Role::Admin | Role::Adult | Role::Kids)), manage: self.admin() }
    }

    fn library_list(&self) -> Vec<Library> {
        self.call(async |client| client.list_libraries().await).map(|list| list.libraries).unwrap_or_else(|problem| {
            log::info!("The libraries weren't had: {problem}");
            Vec::new()
        })
    }

    /// What a library's page is told of the library before it is shown.
    pub fn library_here(&self, library: &str, wide: bool) -> shelves::Here {
        let kind = self.library_list().into_iter().find(|each| each.id == library).map(|each| each.kind);
        let views = if wide { self.saved_views().unwrap_or_default() } else { Vec::new() };
        let views = views.into_iter().filter(|view| view.library_id == library).map(|view| (view.name, view.link));
        shelves::Here { kind, views: views.collect(), admin: self.admin(), wide }
    }

    /// The buttons modules add to titles or to libraries.
    fn module_actions(&self) -> Vec<ModuleAction> {
        self.call(async |client| client.list_module_actions().await).map(|list| list.actions).unwrap_or_default()
    }

    /// The same for one library, by its kind.
    pub fn library_actions(&self, library: &str) -> Vec<ModuleAction> {
        let kind = self.library_list().into_iter().find(|each| each.id == library).map(|each| each.kind);
        let kind = kind.and_then(|kind| serde_json::to_value(kind).ok());
        let kind = kind.as_ref().and_then(|kind| kind.as_str()).unwrap_or_default();
        let takes = |action: &ModuleAction| {
            action.library_kinds.is_empty() || action.library_kinds.iter().any(|each| !kind.is_empty() && each == kind)
        };
        let mine = |action: &ModuleAction| matches!(action.on, ModuleActionOn::Library) && (self.admin() || !action.admin);
        self.module_actions().into_iter().filter(|action| mine(action) && takes(action)).collect()
    }

    /// The rest of what a title's page says.
    pub fn title_more(&self, about: &titles::About) -> titles::More {
        let mut more = titles::More::default();
        if about.id.is_empty() {
            return more;
        }
        let item = |id: &str| self.call(async |client| client.get_item(id).await).ok();
        more.item = item(&about.id);
        let mut above = more.item.as_ref().and_then(|item| item.parent_id.clone());
        // An episode's season, then its show.
        while let Some(found) = above.take().filter(|_| more.above.len() < 2).and_then(|id| item(&id)) {
            above = found.parent_id.clone();
            more.above.insert(0, found);
        }
        if let Some(library) = more.item.as_ref().map(|item| item.library_id.clone()) {
            let found = self.library_list().into_iter().find(|each| each.id == library);
            more.library = found.map(|library| (library.id, library.name));
        }
        if matches!(about.kind.as_str(), "movie" | "disc" | "video" | "show") {
            let query = GetWatchOffersQuery::default();
            more.offers = self.call(async |client| client.get_watch_offers(&about.id, &query).await).ok();
        }
        // How a show's episodes are listed is an administrator's to ask.
        if self.admin() && about.kind == "show" {
            let layout = self.call(async |client| client.get_show_episode_layout(&about.id).await);
            more.own_layout = layout.is_ok_and(|layout| layout.own.is_some());
        }
        if about.is_title() {
            more.modules = self.module_actions();
        }
        more
    }

    /// Lists a show's episodes as the server lists the others.
    pub fn usual_layout(&self, show: &str) -> Result<(), String> {
        self.call(async |client| client.reset_show_episode_layout(show).await)
    }

    /// The rest of what Home says. `pick`: a title is wanted for who can't decide.
    pub fn home_more(&self, pick: bool) -> front::More {
        let scanning = |library: &Library| {
            self.call(async |client| client.get_scan(&library.id).await).is_ok_and(|status| status.scanning)
        };
        front::More { scanning: self.library_list().iter().any(scanning), pick: pick.then(|| self.pick()).flatten() }
    }

    /// Any film or video, another one each time.
    pub fn pick(&self) -> Option<(Box<witty_client_api::types::Item>, Option<String>)> {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.subsec_nanos());
        let query = BrowseTitlesQuery {
            sort: Some(BrowseOrder::Shuffle),
            limit: Some(1),
            titles: Some(BrowseTitles::Video),
            seed: i32::try_from(seed).ok(),
            ..BrowseTitlesQuery::default()
        };
        let page = self.call(async |client| client.browse_titles(&query).await).ok()?;
        let item = page.items.into_iter().next()?;
        let picture = item.pictures.as_ref().and_then(|pictures| pictures.poster.clone());
        let picture = picture.and_then(|id| self.sized_picture(&id, 480));
        Some((Box::new(item), picture))
    }

    pub fn browse_filters(&self, library: &str) -> Result<BrowseFilters, String> {
        let query = GetBrowseFiltersQuery { library: Some(library.to_owned()) };
        self.call(async |client| client.get_browse_filters(&query).await)
    }

    /// How many of a library's titles wait for someone to choose their match.
    pub fn waiting(&self, library: &str) -> i32 {
        let query = GetMatchQueueQuery { library: Some(library.to_owned()), limit: Some(1), ..GetMatchQueueQuery::default() };
        let queue = self.call(async |client| client.get_match_queue(&query).await);
        queue.map_or(0, |queue| queue.counts.iter().find(|count| count.state == "review").map_or(0, |count| count.count))
    }

    /// Reads a library's files: what changed, or all of it. Answers with what to say.
    pub fn scan(&self, library: &str, full: bool) -> Result<String, String> {
        let body = ScanRequest { mode: Some(if full { ScanMode::Full } else { ScanMode::Changes }) };
        let started = self.call(async |client| client.start_scan(library, &body).await)?;
        Ok(match started.outcome {
            ScanOutcome::Started => "Reading the library’s files",
            ScanOutcome::AlreadyRunning => "The library is already being read",
            ScanOutcome::ModuleOff => "The module that reads this library is turned off",
            _ => "There is nothing to read in this library",
        }
        .to_owned())
    }

    // A title's details and pictures, for an administrator. Each change answers with what undoes it.

    pub fn preview_details(&self, target: &str, id: &str) -> Result<MatchPreview, String> {
        self.call(async |client| client.preview_title_match(target, id, &MatchPreviewInput::default()).await)
    }

    /// Fetches these of a title's details again, or all of them.
    pub fn refresh_details(&self, target: &str, id: &str, fields: Option<Vec<String>>) -> Result<String, String> {
        self.call(async |client| client.refresh_title(target, id, &RefreshInput { fields }).await).map(|done| done.batch)
    }

    pub fn undo_details(&self, batch: &str) -> Result<i32, String> {
        let body = UndoInput { batch: batch.to_owned() };
        self.call(async |client| client.undo_meta_batch(&body).await).map(|done| done.undone)
    }

    /// The pictures there are to choose from for a title.
    pub fn title_pictures(&self, of: &titles::Artwork) -> Result<titles::Pictures, String> {
        let editor = self.call(async |client| client.get_title_editor(&of.target, &of.id).await)?;
        let field = editor.fields.iter().find(|field| field.name == of.kind);
        let now = field.map(|field| field.value.clone()).unwrap_or_default();
        let query = ListTitleArtworkQuery { kind: kind_of(of.kind) };
        let (found, warnings) =
            match self.call(async |client| client.list_title_artwork(&of.target, &of.id, &query).await) {
                Ok(found) => (found.candidates, found.warnings),
                Err(problem) => (Vec::new(), vec![problem]),
            };
        let mut choices: Vec<titles::Choice> = Vec::new();
        for choice in found {
            if choice.url.is_empty() || choices.iter().any(|each| each.url == choice.url) {
                continue;
            }
            let Some(shown) = self.shown_from(&choice.url) else { continue };
            choices.push(titles::Choice { in_use: choice.selected || choice.url == now, shown, from: choice.source_label, url: choice.url });
        }
        let has = |kind: &str| editor.fields.iter().any(|field| field.name == kind);
        Ok(titles::Pictures {
            kinds: titles::PICTURES.iter().map(|(kind, _)| *kind).filter(|kind| has(kind)).collect(),
            choices,
            warnings,
            has: !now.is_empty(),
            reverts: field.is_some_and(|field| field.can_revert),
            name: editor.name,
        })
    }

    /// Where a picture that isn't the title's yet is drawn from: the server's own address, or through the server, so
    /// that this device never asks anybody else for it.
    fn shown_from(&self, url: &str) -> Option<String> {
        if url.starts_with("/api/") {
            return Some(url.to_owned());
        }
        let query = PreviewArtworkQuery { src: url.to_owned() };
        self.call(async |client| client.preview_artwork_path(&query)).ok()
    }

    /// Uses a picture for a title. None: it has none from now on.
    pub fn use_picture(&self, of: &titles::Artwork, url: &str) -> Result<String, String> {
        let fields = vec![FieldValue { name: of.kind.to_owned(), value: url.to_owned() }];
        let body = TitleEdit { fields: Some(fields), ..TitleEdit::default() };
        self.call(async |client| client.edit_title(&of.target, &of.id, &body).await).map(|done: EditorResult| done.batch)
    }

    pub fn revert_picture(&self, of: &titles::Artwork) -> Result<String, String> {
        let body = FieldRevert { field: of.kind.to_owned() };
        self.call(async |client| client.revert_title_field(&of.target, &of.id, &body).await).map(|done| done.batch)
    }

    /// Takes a picture out of the video, and uses it.
    pub fn use_frame(&self, of: &titles::Artwork) -> Result<String, String> {
        let taken = self.call(async |client| client.grab_title_frame(&of.target, &of.id).await)?;
        self.use_picture(of, &taken.url)
    }

    /// Sends a picture of the administrator's own, and uses it.
    pub fn send_picture(&self, of: &titles::Artwork, data: Vec<u8>) -> Result<String, String> {
        let kind = picture_type(&data).ok_or("Choose a PNG, JPEG, GIF or WebP picture.")?;
        let data = Bytes::from(data);
        let sent =
            self.call(async |client| client.stage_title_art(&of.target, &of.id, of.kind, kind, data).await)?;
        self.use_picture(of, &sent.url)
    }
}
