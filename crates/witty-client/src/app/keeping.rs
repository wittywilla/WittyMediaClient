//! What the app does with the titles kept on this device: its two screens (the list, and the choice of a size), playing a
//! copy with no server, and starting on the list when the server can't be reached. The kept titles themselves are
//! `crate::downloads`; this is only how the app puts them to use.

use witty_client_api::types::{Playback, PlaybackKind, PlaybackMethod};

use super::*;

impl Client {
    /// Opens the list of what is kept.
    pub(super) fn open_downloads(&mut self) {
        self.tend_downloads();
        self.screen = Screen::Downloads(Box::default());
    }

    /// Removes what was watched and fetches what is wanted next.
    pub(super) fn tend_downloads(&mut self) {
        self.downloads.nudge();
        let playing = self.film.as_ref().and_then(|film| film.local.clone());
        self.downloads.clear_watched(&[], playing.as_deref());
        let Some(api) = self.api.clone().filter(|_| self.downloads.plan().tend) else { return };
        let downloads = self.downloads.clone();
        self.work.start(move || {
            downloads.tend(&api, playing.as_deref());
            Done::Saved
        });
    }

    /// A route or a button of a page that is about what is kept. `true` when it was one.
    pub(super) fn keeping_route(&mut self, to: &str) -> bool {
        if matches!(to, "/downloads" | "native:downloads") {
            if matches!(self.screen, Screen::Page | Screen::Downloads(_)) {
                self.open_downloads();
            }
            return true;
        }
        let Some(item) = to.strip_prefix("native:download/") else { return false };
        if matches!(self.screen, Screen::Page) {
            self.open_sizes(item);
        }
        true
    }

    /// Asks the server what a title can be kept as.
    fn open_sizes(&mut self, item: &str) {
        let mut choosing = dscreen::Choosing { item: item.to_owned(), offer: None, problem: None, scrolled: None };
        match self.api.clone() {
            Some(api) if self.downloads.allowed() => {
                let item = item.to_owned();
                self.work.start(move || Done::Offer(item.clone(), api.offer(&item)));
            }
            Some(_) => choosing.problem = Some("Downloads are turned off for this profile.".into()),
            None => choosing.problem = Some("Sign in to keep a title on this device.".into()),
        }
        self.screen = Screen::Sizes(Box::new(choosing));
    }

    /// The server said what a title can be kept as.
    pub(super) fn offer_arrived(&mut self, item: &str, result: Result<Offer, String>) {
        let Screen::Sizes(choosing) = &mut self.screen else { return };
        if choosing.item != item {
            return;
        }
        match result {
            // Nothing to choose between: keep it.
            Ok(offer) if offer.options.len() == 1 => self.keep_as(item, &offer, 0),
            Ok(offer) if offer.options.is_empty() => {
                choosing.problem = Some("The server has no size to keep this title at.".into());
            }
            Ok(offer) => choosing.offer = Some(offer),
            Err(problem) => choosing.problem = Some(problem),
        }
    }

    /// Queues what was offered at one of the sizes. On the list when it is, on the sizes with the reason when not.
    fn keep_as(&mut self, item: &str, offer: &Offer, at: usize) {
        let Some(choice) = offer.options.get(at) else { return };
        // A show's choices lead to sizes of their own.
        if offer.kind == "show" {
            return self.open_sizes(&choice.quality);
        }
        let show = offer.series.as_ref().map(|(show, _)| show.clone());
        let specs: Vec<Spec> = offer
            .parts
            .iter()
            .filter_map(|part| {
                let size = part.sizes.iter().find(|size| size.quality == choice.quality)?;
                Some(part.spec(size, show.clone()))
            })
            .collect();
        let added = match specs.as_slice() {
            [one] if offer.series.is_none() => self.downloads.add(one.clone()),
            _ => self.downloads.add_all(specs).map(drop),
        };
        match added {
            Ok(()) => {
                if let Some((show, title)) = &offer.series {
                    self.downloads.keep_series(show, title, &choice.quality, &choice.label);
                }
                self.open_downloads();
            }
            Err(why) => {
                if let Screen::Sizes(choosing) = &mut self.screen
                    && choosing.item == item
                {
                    choosing.problem = Some(why);
                }
            }
        }
    }

    /// A button of the list or of the sizes. `true` when it was one.
    pub(super) fn keeping(&mut self, name: &str, ask: &mut Ask) -> bool {
        if name == dscreen::TRY_AGAIN {
            self.try_online();
        } else if name == dscreen::WIFI_ONLY {
            let on = !self.downloads.snapshot().wifi_only;
            self.downloads.set_wifi_only(on);
        } else if name == dscreen::REMOVE_WATCHED {
            let on = !self.downloads.snapshot().remove_watched;
            self.downloads.set_remove_watched(on);
            self.tend_downloads();
        } else if name == dscreen::SIGN_IN {
            self.offline = None;
            self.downloads.set_account(None, None);
            self.screen = Screen::Connect { problem: None, busy: false };
        } else if let Some(at) = dscreen::size_of(name) {
            let Screen::Sizes(choosing) = &self.screen else { return true };
            let (item, offer) = (choosing.item.clone(), choosing.offer.clone());
            if let Some(offer) = offer {
                self.keep_as(&item, &offer, at);
            }
        } else if let Some((row, button)) = dscreen::button_of(name) {
            let Screen::Downloads(list) = &mut self.screen else { return true };
            let Some(id) = list.ids.get(row).cloned() else { return true };
            list.note = None;
            match button {
                downloads::Button::Play => self.play_copy(&id, false),
                downloads::Button::Pause => self.downloads.pause(&id),
                downloads::Button::Resume => self.downloads.resume(&id),
                downloads::Button::Cancel | downloads::Button::Delete | downloads::Button::Stop => {
                    self.downloads.remove(&id);
                }
                downloads::Button::Save => self.save_copy(&id),
            }
        } else {
            return false;
        }
        ask.refresh();
        true
    }

    /// Gives a kept song to the rest of the device: a save dialog on a computer, the share sheet on a phone.
    fn save_copy(&mut self, id: &str) {
        let done = self.downloads.local(id).and_then(|local| {
            let from = url::Url::parse(&local.url).ok().and_then(|url| url.to_file_path().ok());
            let from = from.ok_or("The file's place can't be read.")?;
            let name = downloads::save_name(&local.title, &from);
            crate::picker::give(from, &name)
        });
        if let (Err(why), Screen::Downloads(list)) = (done, &mut self.screen) {
            list.note = Some(why);
        }
    }

    /// Plays a copy kept on this device, from where this device left it. `asked`: the server was asked just now what the
    /// title marks.
    pub(super) fn play_copy(&mut self, id: &str, asked: bool) {
        let local = match self.downloads.local(id) {
            Ok(local) => local,
            Err(why) => {
                if let Screen::Downloads(list) = &mut self.screen {
                    list.note = Some(why);
                }
                return;
            }
        };
        if !self.copy_may_play(id, &local, asked) {
            return;
        }
        let playback = Playback {
            id: String::new(),
            method: PlaybackMethod::Direct,
            reasons: Vec::new(),
            url: Secret::new(local.url),
            mime_type: String::new(),
            position_ms: local.position_ms,
            runtime_ms: local.runtime_ms,
            audio_track: None,
            subtitle_track: None,
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            kind: if local.audio_only { PlaybackKind::Music } else { PlaybackKind::Film },
            has_video: !local.audio_only,
            next: None,
            segments: Vec::new(),
            max_speed_percent: None,
            volume_milli_db: None,
            filters: local.marks,
            aspect_ratio: None,
            stereo3d: None,
            route: None,
            chapters: Vec::new(),
            source: None,
            ladder: None,
        };
        let named = Named { title: local.title, ..Named::default() };
        self.start(local.item, playback, named, true);
        if let Some(film) = &mut self.film {
            film.local = Some(id.to_owned());
            film.view.served.local = true;
            film.view.served.local = true;
        }
    }

    /// The server is there: what is kept is its account's, and what is owed it is settled.
    pub(super) fn after_sign_in(&mut self, api: &Api) {
        self.offline = None;
        self.diag_signed_in(Some(api));
        let name = api.name().map_or_else(|| self.name.clone(), str::to_owned);
        self.downloads.set_account(Some(Who { server: api.server().to_owned(), name }), Some(api.clone()));
        let (downloads, api) = (self.downloads.clone(), api.clone());
        self.work.start(move || {
            downloads.refresh(&api);
            Done::Saved
        });
    }

    /// The server didn't answer to a kept sign-in: the app opens on what is kept on this device.
    pub(super) fn go_offline(&mut self, problem: String) {
        log::info!("No server: {problem}");
        // Each time the server still doesn't answer, the wait is longer.
        let mut backoff = self.offline.as_ref().map(|offline| offline.backoff).unwrap_or_default();
        let next_try = backoff.next(Instant::now());
        self.offline = Some(Offline { problem, next_try, trying: false, backoff });
        if !matches!(self.screen, Screen::Player) {
            self.open_downloads();
        }
    }

    /// Asks the server again, while staying where this is.
    fn try_online(&mut self) {
        let Some(server) = self.current_server() else { return };
        let Some(kept) = self.folder.as_deref().and_then(|folder| keep::load(folder, &server)) else { return };
        let Some(offline) = &mut self.offline else { return };
        offline.trying = true;
        self.ask_if_signed_in(kept);
    }

    pub(super) fn keeping_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        // A television keeps nothing to show: it says what is the matter and waits, going on by itself.
        if viewport.tv
            && let (Screen::Downloads(_), Some(offline)) = (&self.screen, &self.offline)
        {
            let words = if offline.trying { "Asking the server again…" } else { offline.problem.as_str() };
            let mut scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                screens::message(viewport, theme, text, words, false, true)
            });
            if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of(screens::RETRY)) {
                node.action = Some(Action::App(dscreen::TRY_AGAIN));
            }
            return scene;
        }
        match &mut self.screen {
            Screen::Downloads(list) => {
                // Where the list was scrolled to is only in the scene on the screen.
                if let Some(before) = before
                    && !std::mem::take(&mut list.fresh)
                    && before.id == NodeId::of("Downloads")
                {
                    list.scrolled = before.scrollers.first().map(|found| found.offset);
                }
                let snapshot = self.downloads.snapshot();
                list.ids = snapshot.rows.iter().map(|row| row.id.clone()).collect();
                let trying = self.offline.as_ref().is_some_and(|offline| offline.trying);
                let note = if trying { Some("Asking the server again…") } else { list.note.as_deref() };
                let view = dscreen::View {
                    snapshot: &snapshot,
                    offline: self.offline.as_ref().map(|offline| offline.problem.as_str()),
                    note,
                    scrolled: list.scrolled,
                    back: !self.trail.is_empty(),
                };
                screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    dscreen::downloads(viewport, theme, text, &view)
                })
            }
            Screen::Sizes(choosing) => {
                if let Some(before) = before
                    && before.id == NodeId::of("KeepSizes")
                {
                    choosing.scrolled = before.scrollers.first().map(|found| found.offset);
                }
                let free = self.folder.as_deref().and_then(downloads::free_space);
                let view = dscreen::Sizes {
                    title: choosing.offer.as_ref().map_or("", |offer| offer.title.as_str()),
                    loading: choosing.offer.is_none() && choosing.problem.is_none(),
                    problem: choosing.problem.as_deref(),
                    choices: choosing.offer.as_ref().map_or(&[][..], |offer| offer.options.as_slice()),
                    title_is_show: choosing.offer.as_ref().is_some_and(|offer| offer.kind == "show"),
                    free,
                    scrolled: choosing.scrolled,
                };
                screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    dscreen::sizes_screen(viewport, theme, text, &view)
                })
            }
            _ => unreachable!("only the screens of kept titles come here"),
        }
    }

    /// Redraws the list when something about what is kept changed, and asks the server again, by itself, now and then.
    pub(super) fn keeping_wake(&mut self, ask: &mut Ask) {
        let on_list = matches!(self.screen, Screen::Downloads(_));
        self.downloads.watching(on_list);
        if self.downloads.take_changed() && on_list {
            ask.refresh();
        }
        let due = on_list
            && self.offline.as_ref().is_some_and(|offline| !offline.trying && offline.next_try <= Instant::now());
        if due {
            self.try_online();
            ask.refresh();
        }
    }

    /// When the app wants to wake to ask the server again, which is only while it is on the list with nowhere else to go.
    pub(super) fn keeping_alarm(&self) -> Option<Instant> {
        let offline = self.offline.as_ref().filter(|offline| !offline.trying)?;
        matches!(self.screen, Screen::Downloads(_)).then_some(offline.next_try)
    }
}
