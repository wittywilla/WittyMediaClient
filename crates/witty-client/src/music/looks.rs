//! How the full music player looks: where things stand, what is behind them, and which songs or albums have a look of
//! their own. The cover's own look is `prefs::ArtLook`.

use serde::{Deserialize, Serialize};

use crate::prefs::ArtLook;

/// The most songs and albums with a look of their own that are kept.
const MOST: usize = 400;

/// Where things stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Classic,
    Side,
    Big,
    Minimal,
}

impl Layout {
    pub const ALL: [Self; 4] = [Self::Classic, Self::Side, Self::Big, Self::Minimal];

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Side => "Side by side",
            Self::Big => "Big cover",
            Self::Minimal => "Minimal",
        }
    }
}

/// What is behind the player when nothing moves there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backing {
    Glow,
    #[default]
    Blur,
    Cover,
    Plain,
}

impl Backing {
    pub const ALL: [Self; 4] = [Self::Glow, Self::Blur, Self::Cover, Self::Plain];

    pub fn name(self) -> &'static str {
        match self {
            Self::Glow => "Glow",
            Self::Blur => "Blurred cover",
            Self::Cover => "Whole cover",
            Self::Plain => "Plain",
        }
    }
}

/// What was chosen, for every song or for some: the rest is left to the next wider choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    pub art: Option<ArtLook>,
    pub layout: Option<Layout>,
    pub backing: Option<Backing>,
    pub reflection: Option<bool>,
}

impl Chosen {
    /// This one over a wider one.
    pub fn over(self, wider: Self) -> Self {
        Self {
            art: self.art.or(wider.art),
            layout: self.layout.or(wider.layout),
            backing: self.backing.or(wider.backing),
            reflection: self.reflection.or(wider.reflection),
        }
    }
}

/// Whose look is changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Whose {
    #[default]
    Every,
    Album,
    Song,
}

/// Every look that is kept: the one of every song, and those of some by their ids, the newest last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    pub every: Chosen,
    pub own: Vec<(String, Chosen)>,
}

impl Looks {
    pub fn of(&self, id: &str) -> Option<Chosen> {
        self.own.iter().find(|(own, _)| own == id).map(|(_, look)| *look)
    }

    /// Gives a song or an album its own look, or with `None` takes it away.
    pub fn set(&mut self, id: &str, look: Option<Chosen>) {
        self.own.retain(|(own, _)| own != id);
        if let Some(look) = look.filter(|_| !id.is_empty()) {
            self.own.push((id.to_owned(), look));
        }
        let over = self.own.len().saturating_sub(MOST);
        self.own.drain(..over);
    }

    /// What a song looks like: its own look, else its album's, else every song's.
    pub fn seen(&self, song: &str, album: Option<&str>) -> Chosen {
        let album = album.and_then(|id| self.of(id)).unwrap_or_default();
        self.of(song).unwrap_or_default().over(album).over(self.every)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_songs_own_look_wins_over_its_albums_and_every_songs() {
        let mut looks = Looks::default();
        looks.every.layout = Some(Layout::Side);
        looks.set("album", Some(Chosen { layout: Some(Layout::Big), backing: Some(Backing::Plain), ..Chosen::default() }));
        looks.set("song", Some(Chosen { backing: Some(Backing::Glow), ..Chosen::default() }));
        let seen = looks.seen("song", Some("album"));
        assert_eq!((seen.layout, seen.backing), (Some(Layout::Big), Some(Backing::Glow)));
        assert_eq!(looks.seen("other", None).layout, Some(Layout::Side));
        looks.set("song", None);
        assert_eq!(looks.seen("song", Some("album")).backing, Some(Backing::Plain));
        for at in 0..MOST + 5 {
            looks.set(&at.to_string(), Some(Chosen::default()));
        }
        assert_eq!(looks.own.len(), MOST);
    }
}
