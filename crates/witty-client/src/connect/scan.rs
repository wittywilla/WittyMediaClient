//! The codes a server shows to connect a device or sign one in, and reading them from a camera: what is in the QR code,
//! and finding it in a picture.
//!
//! What a code says is a link: `wms://pair?v=1&u=<the server's address>&c=<the code>` (a server may add `s`, its id, and
//! `k`, a check it makes over the others, which an app sends back as it is). The ordinary web address of the approval page,
//! `https://server/pair?code=…`, says the same, so a code made for a phone with no app works here too.

use url::Url;

use crate::address;

/// What a code or a link says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// The server's address, when the link names one.
    pub server: Option<String>,
    /// The server's id, when the link names one.
    pub id: Option<String>,
    /// The code, as the server shows it: capital letters and digits.
    pub code: String,
    /// The server's own check over the link, to send back untouched.
    pub check: Option<String>,
}

/// The longest code or link that is read.
const LONGEST: usize = 512;

/// A code that was typed or pasted, as the server knows it: letters and digits, in capitals, with spaces and dashes
/// taken out. `None` when nothing is left, or what is left is too long to be one.
pub fn tidy(typed: &str) -> Option<String> {
    let code: String =
        typed.chars().filter(|char| char.is_ascii_alphanumeric()).map(|char| char.to_ascii_uppercase()).collect();
    (!code.is_empty() && code.len() <= 16).then_some(code)
}

/// What a QR code, a pasted link or a typed code says, or `None` when it is none of those.
pub fn parse(text: &str) -> Option<Link> {
    let text = text.trim();
    if text.is_empty() || text.len() > LONGEST {
        return None;
    }
    if !text.contains("://") {
        return tidy(text).map(|code| Link { code, ..Link::default() });
    }
    let url = Url::parse(text).ok()?;
    let pairs = |name: &str| url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned());
    match url.scheme() {
        "wms" if url.host_str() == Some("pair") => {
            let server = pairs("u").and_then(|server| address::normalise(&server).ok());
            // A link that names a server it can't use is not one to follow.
            if pairs("u").is_some() && server.is_none() {
                return None;
            }
            Some(Link { server, id: pairs("s"), code: tidy(&pairs("c")?)?, check: pairs("k") })
        }
        "http" | "https" if url.path().trim_end_matches('/').ends_with("/pair") => {
            let server = address::normalise(&url.origin().ascii_serialization()).ok()?;
            Some(Link { server: Some(server), id: None, code: tidy(&pairs("code")?)?, check: None })
        }
        _ => None,
    }
}

/// What a QR code says. Unlike what is typed, it is a link or the letters of a code and nothing else: a code from a
/// box of cereal has letters too, and isn't one.
pub fn parse_code(text: &str) -> Option<Link> {
    let link = parse(text)?;
    let text = text.trim();
    let bare = text.chars().all(|char| char.is_ascii_uppercase() || char.is_ascii_digit() || char == '-');
    (text.contains("://") || bare && link.code.len() == super::pad::LENGTH).then_some(link)
}

/// The link in the QR code of a device that waits to be let in: the server's own page for approving, so any phone's camera
/// opens it, and this app's reads it too. The PIN isn't in it: whoever approves reads that off the screen they look at.
pub fn link(server: &str, code: &str) -> String {
    format!("{server}/pair?code={}", tidy(code).unwrap_or_default())
}

/// A picture from a camera, as the brightness of each pixel, row after row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub luma: Vec<u8>,
}

impl Frame {
    pub fn new(width: usize, height: usize, luma: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && luma.len() == width * height).then_some(Self { width, height, luma })
    }

    /// The same picture as colours the screen can draw, for the preview. Shrunk to fit inside `side` pixels so that a
    /// camera's full frame isn't kept as a picture.
    pub fn preview(&self, side: usize) -> Option<(usize, usize, Vec<u8>)> {
        let step = self.width.max(self.height).div_ceil(side.max(1)).max(1);
        let (w, h) = (self.width / step, self.height / step);
        if w == 0 || h == 0 {
            return None;
        }
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let grey = self.luma[y * step * self.width + x * step];
                rgba.extend_from_slice(&[grey, grey, grey, 255]);
            }
        }
        Some((w, h, rgba))
    }
}

/// The text of the first QR code in a picture.
pub fn read(frame: &Frame) -> Option<String> {
    let mut prepared =
        rqrr::PreparedImage::prepare_from_greyscale(frame.width, frame.height, |x, y| frame.luma[y * frame.width + x]);
    prepared.detect_grids().into_iter().find_map(|grid| grid.decode().ok().map(|(_, content)| content))
}

#[cfg(test)]
mod tests {
    use qrcodegen::{QrCode, QrCodeEcc};

    use super::*;

    #[test]
    fn the_link_a_device_shows_is_read_back_the_same() {
        for server in ["http://192.168.1.20:9797", "https://media.example.com", "http://[fd00::1]:9797"] {
            let shown = link(server, "K7M-P2Q");
            let read = read(&picture(&shown)).and_then(|text| parse(&text)).unwrap();
            assert_eq!((read.server.as_deref(), read.code.as_str()), (Some(server), "K7MP2Q"));
        }
    }

    /// A QR code as a camera would hand it over: dark on light, with its quiet edge, each module several pixels.
    fn picture(text: &str) -> Frame {
        let code = QrCode::encode_text(text, QrCodeEcc::Medium).unwrap();
        let (module, edge) = (5_usize, 4_usize);
        let side = (code.size() as usize + 2 * edge) * module;
        let mut luma = vec![255_u8; side * side];
        for y in 0..code.size() {
            for x in 0..code.size() {
                if !code.get_module(x, y) {
                    continue;
                }
                for dy in 0..module {
                    for dx in 0..module {
                        luma[((y as usize + edge) * module + dy) * side + (x as usize + edge) * module + dx] = 0;
                    }
                }
            }
        }
        Frame::new(side, side, luma).unwrap()
    }

    #[test]
    fn a_qr_code_in_a_picture_is_read() {
        let said = "wms://pair?v=1&u=http%3A%2F%2F192.168.1.20%3A8123&c=K7MP2Q".to_owned();
        assert_eq!(read(&picture(&said)).as_deref(), Some(said.as_str()));
        assert_eq!(read(&Frame::new(40, 40, vec![200; 1600]).unwrap()), None);
    }

    #[test]
    fn a_link_names_the_server_and_the_code() {
        let said = "wms://pair?v=1&u=http%3A%2F%2F192.168.1.20%3A8123&c=K7MP2Q".to_owned();
        assert_eq!(
            parse(&said),
            Some(Link { server: Some("http://192.168.1.20:8123".into()), code: "K7MP2Q".into(), ..Link::default() })
        );
        let with_id = "wms://pair?v=1&s=abc&u=http%3A%2F%2F10.0.0.5%3A8123&c=k7mp-2q&k=sealed";
        let link = parse(with_id).unwrap();
        assert_eq!(
            (link.id.as_deref(), link.code.as_str(), link.check.as_deref()),
            (Some("abc"), "K7MP2Q", Some("sealed"))
        );
    }

    #[test]
    fn the_approval_pages_address_says_the_same() {
        let link = parse("http://192.168.1.20:8123/pair?code=k7mp2q").unwrap();
        assert_eq!((link.server.as_deref(), link.code.as_str()), (Some("http://192.168.1.20:8123"), "K7MP2Q"));
        assert_eq!(
            parse("https://example.com/pair?code=k7mp2q").unwrap().server.as_deref(),
            Some("https://example.com")
        );
    }

    #[test]
    fn a_typed_code_is_tidied_and_what_is_not_a_code_is_refused() {
        assert_eq!(parse(" k7mp-2q ").map(|link| link.code), Some("K7MP2Q".to_owned()));
        assert_eq!(tidy("123 456").as_deref(), Some("123456"));
        assert_eq!(tidy("   "), None);
        assert_eq!(tidy("0123456789012345678"), None);
        // Another scheme, another page, a server that plain HTTP may not reach, and a link with no code are all refused.
        assert_eq!(parse("javascript://pair?c=1"), None);
        assert_eq!(parse("https://example.com/other?code=123456"), None);
        assert_eq!(parse("wms://pair?v=1&u=http%3A%2F%2Fexample.com&c=123456"), None);
        assert_eq!(parse("wms://pair?v=1&u=http%3A%2F%2F10.0.0.5%3A8123"), None);
        assert_eq!(parse(&"x".repeat(600)), None);
    }

    #[test]
    fn a_preview_fits_the_side_it_is_given() {
        let frame = Frame::new(1280, 720, vec![90; 1280 * 720]).unwrap();
        let (w, h, rgba) = frame.preview(160).unwrap();
        assert!(w <= 160 && h <= 160 && w > 0 && h > 0);
        assert_eq!(rgba.len(), w * h * 4);
        assert!(Frame::new(2, 2, vec![0; 3]).is_none());
    }
}
