//! An artist's page with nothing told about them says to an administrator why: biographies and photos are only looked up
//! when the server's setting for it is on.

use witty_screens::{Document, Node, PropsExt};

use super::{Client, Done};
use crate::ops::{Answer, Op};

const HINT: &str = "app/artist-lookup";
const WORDS: &str = "Biographies and photos can come from Wikipedia, if you turn on \"Look up artists online\" in \
    Settings. An artist.jpg in their folder is used first.";

/// Where the header of an artist's page is, when it has no words about them and no hint yet.
fn untold(document: &Document) -> Option<usize> {
    if document.page.id != "detail-artist" || document.find(HINT).is_some() {
        return None;
    }
    let sections = &document.root.children;
    let at = sections.iter().position(|section| section.component == "DetailHeader")?;
    sections[at].props.text("overview").is_empty().then_some(at)
}

/// Puts the hint under the header.
fn hint(document: &mut Document) {
    let Some(at) = untold(document) else { return };
    let mut line = Node { component: "Text".into(), id: HINT.into(), ..Node::default() };
    line.props.insert("text".into(), WORDS.into());
    line.props.insert("role".into(), "caption".into());
    document.root.children.insert(at + 1, line);
}

impl Client {
    /// A page came: for an administrator, an artist's with nothing about them has the server asked whether it looks.
    pub(super) fn ask_artist_lookup(&mut self, id: u64, document: &Document) {
        let Some(api) = self.api.clone().filter(|api| api.admin()) else { return };
        if untold(document).is_none() {
            return;
        }
        let document = Box::new(document.clone());
        self.work.start(move || {
            let off = matches!(api.run(&Op::Settings), Ok(Answer::Settings(found)) if !found.music_info_online);
            Done::ArtistLookup(id, off.then_some(document))
        });
    }

    /// It doesn't look: the page says so.
    pub(super) fn artist_lookup_off(&mut self, id: u64, mut document: Box<Document>) {
        hint(&mut document);
        self.arrived.push((id, document));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str, overview: &str) -> Document {
        let mut document = Document::default();
        document.page.id = id.into();
        let mut header = Node { component: "DetailHeader".into(), id: "header".into(), ..Node::default() };
        header.props.insert("overview".into(), overview.into());
        document.root.children.push(header);
        document
    }

    #[test]
    fn only_an_artist_nothing_is_told_of_has_the_hint_once() {
        let mut bare = page("detail-artist", "");
        hint(&mut bare);
        hint(&mut bare);
        assert_eq!(bare.root.children.len(), 2);
        for mut other in [page("detail-artist", "Plays the fiddle."), page("detail-album", "")] {
            hint(&mut other);
            assert_eq!(other.root.children.len(), 1);
        }
    }
}
