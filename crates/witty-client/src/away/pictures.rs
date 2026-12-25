//! The pictures that a television and the phone that sets it up both show, for a person to compare: one path each, from
//! Noto Emoji (OFL 1.1, `assets/tv-pictures/OFL.txt`), the same on every device. The words are `wms_connect::tv::PICTURES`.

/// How wide the drawings' own grid is, and the one of `Paint::Icon`.
const GRID: f64 = 256.0;
const ICONS: f64 = 24.0;

const ALL: [(&str, &str); 64] = [
    ("anchor", include_str!("../../assets/tv-pictures/anchor.svg")),
    ("apple", include_str!("../../assets/tv-pictures/apple.svg")),
    ("balloon", include_str!("../../assets/tv-pictures/balloon.svg")),
    ("banana", include_str!("../../assets/tv-pictures/banana.svg")),
    ("bell", include_str!("../../assets/tv-pictures/bell.svg")),
    ("bicycle", include_str!("../../assets/tv-pictures/bicycle.svg")),
    ("bird", include_str!("../../assets/tv-pictures/bird.svg")),
    ("boat", include_str!("../../assets/tv-pictures/boat.svg")),
    ("book", include_str!("../../assets/tv-pictures/book.svg")),
    ("bread", include_str!("../../assets/tv-pictures/bread.svg")),
    ("bridge", include_str!("../../assets/tv-pictures/bridge.svg")),
    ("butterfly", include_str!("../../assets/tv-pictures/butterfly.svg")),
    ("cactus", include_str!("../../assets/tv-pictures/cactus.svg")),
    ("cake", include_str!("../../assets/tv-pictures/cake.svg")),
    ("camera", include_str!("../../assets/tv-pictures/camera.svg")),
    ("candle", include_str!("../../assets/tv-pictures/candle.svg")),
    ("car", include_str!("../../assets/tv-pictures/car.svg")),
    ("carrot", include_str!("../../assets/tv-pictures/carrot.svg")),
    ("castle", include_str!("../../assets/tv-pictures/castle.svg")),
    ("cat", include_str!("../../assets/tv-pictures/cat.svg")),
    ("chair", include_str!("../../assets/tv-pictures/chair.svg")),
    ("cherry", include_str!("../../assets/tv-pictures/cherry.svg")),
    ("clock", include_str!("../../assets/tv-pictures/clock.svg")),
    ("cloud", include_str!("../../assets/tv-pictures/cloud.svg")),
    ("crown", include_str!("../../assets/tv-pictures/crown.svg")),
    ("cup", include_str!("../../assets/tv-pictures/cup.svg")),
    ("dog", include_str!("../../assets/tv-pictures/dog.svg")),
    ("drum", include_str!("../../assets/tv-pictures/drum.svg")),
    ("elephant", include_str!("../../assets/tv-pictures/elephant.svg")),
    ("feather", include_str!("../../assets/tv-pictures/feather.svg")),
    ("fish", include_str!("../../assets/tv-pictures/fish.svg")),
    ("flag", include_str!("../../assets/tv-pictures/flag.svg")),
    ("flower", include_str!("../../assets/tv-pictures/flower.svg")),
    ("guitar", include_str!("../../assets/tv-pictures/guitar.svg")),
    ("hammer", include_str!("../../assets/tv-pictures/hammer.svg")),
    ("hat", include_str!("../../assets/tv-pictures/hat.svg")),
    ("heart", include_str!("../../assets/tv-pictures/heart.svg")),
    ("horse", include_str!("../../assets/tv-pictures/horse.svg")),
    ("house", include_str!("../../assets/tv-pictures/house.svg")),
    ("key", include_str!("../../assets/tv-pictures/key.svg")),
    ("ladder", include_str!("../../assets/tv-pictures/ladder.svg")),
    ("lamp", include_str!("../../assets/tv-pictures/lamp.svg")),
    ("leaf", include_str!("../../assets/tv-pictures/leaf.svg")),
    ("lemon", include_str!("../../assets/tv-pictures/lemon.svg")),
    ("lion", include_str!("../../assets/tv-pictures/lion.svg")),
    ("moon", include_str!("../../assets/tv-pictures/moon.svg")),
    ("mountain", include_str!("../../assets/tv-pictures/mountain.svg")),
    ("mushroom", include_str!("../../assets/tv-pictures/mushroom.svg")),
    ("owl", include_str!("../../assets/tv-pictures/owl.svg")),
    ("pencil", include_str!("../../assets/tv-pictures/pencil.svg")),
    ("penguin", include_str!("../../assets/tv-pictures/penguin.svg")),
    ("pineapple", include_str!("../../assets/tv-pictures/pineapple.svg")),
    ("plane", include_str!("../../assets/tv-pictures/plane.svg")),
    ("rainbow", include_str!("../../assets/tv-pictures/rainbow.svg")),
    ("ring", include_str!("../../assets/tv-pictures/ring.svg")),
    ("robot", include_str!("../../assets/tv-pictures/robot.svg")),
    ("rocket", include_str!("../../assets/tv-pictures/rocket.svg")),
    ("scissors", include_str!("../../assets/tv-pictures/scissors.svg")),
    ("snail", include_str!("../../assets/tv-pictures/snail.svg")),
    ("star", include_str!("../../assets/tv-pictures/star.svg")),
    ("sun", include_str!("../../assets/tv-pictures/sun.svg")),
    ("train", include_str!("../../assets/tv-pictures/train.svg")),
    ("tree", include_str!("../../assets/tv-pictures/tree.svg")),
    ("umbrella", include_str!("../../assets/tv-pictures/umbrella.svg")),
];

/// The picture for a word, as `Paint::Icon` takes it. `None` for a word there is no picture of: then there is nothing to
/// compare, and nothing may be said yes to.
pub fn icon(word: &str) -> Option<String> {
    let (_, svg) = ALL.iter().find(|(name, _)| *name == word)?;
    let path = svg.split_once(" d=\"")?.1.split_once('"')?.0;
    Some(format!("outline:{}", smaller(path)))
}

/// Whether there is a picture for the word.
pub fn known(word: &str) -> bool {
    ALL.iter().any(|(name, _)| *name == word)
}

/// The same outline on the icons' grid. All its numbers are lengths: the drawings have only M, L, H, V, Q, C and Z.
fn smaller(path: &str) -> String {
    let mut out = String::with_capacity(path.len() * 2);
    let mut number = String::new();
    let put = |number: &mut String, out: &mut String| {
        if let Ok(length) = number.parse::<f64>() {
            out.push_str(&format!("{:.4} ", length * ICONS / GRID));
        }
        number.clear();
    };
    for letter in path.chars() {
        match letter {
            '0'..='9' | '.' => number.push(letter),
            '-' => {
                put(&mut number, &mut out);
                number.push('-');
            }
            _ => {
                put(&mut number, &mut out);
                if letter.is_ascii_alphabetic() {
                    out.push(letter);
                }
            }
        }
    }
    put(&mut number, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_the_helper_may_say_has_a_picture() {
        for word in wms_connect::tv::PICTURES {
            assert!(icon(word).is_some_and(|icon| icon.len() > 40), "{word}");
        }
        assert_eq!((icon("dragon"), known("dragon"), known("drum")), (None, false, true));
        assert_eq!(smaller("M128-256Q0 32.5Z"), "M12.0000 -24.0000 Q0.0000 3.0469 Z");
    }
}
