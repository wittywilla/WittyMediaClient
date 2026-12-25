//! Karaoke's Voice settings: what can be done to the singer's part and to the music under it, once a song is in
//! separate parts. Kept as one number for each control, in the order of [`CONTROLS`].

use witty_sound::Voice;

pub struct Control {
    /// The heading it is under.
    pub group: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub unit: &'static str,
    /// Where it does nothing.
    pub off: f32,
}

pub type Values = [f32; 15];

pub const CONTROLS: [Control; 15] = [
    Control {
        group: "Voice tone",
        label: "Low cut",
        help: "Takes out rumble and breath below this",
        min: 20.0,
        max: 400.0,
        step: 10.0,
        unit: "Hz",
        off: 20.0,
    },
    Control {
        group: "Voice tone",
        label: "Warmth",
        help: "The low end of the voice",
        min: -12.0,
        max: 12.0,
        step: 1.0,
        unit: "dB",
        off: 0.0,
    },
    Control {
        group: "Voice tone",
        label: "Presence",
        help: "Brings the words forward",
        min: -12.0,
        max: 12.0,
        step: 1.0,
        unit: "dB",
        off: 0.0,
    },
    Control {
        group: "Voice tone",
        label: "Air",
        help: "Brightness and breath on top",
        min: -12.0,
        max: 12.0,
        step: 1.0,
        unit: "dB",
        off: 0.0,
    },
    Control {
        group: "Voice dynamics and place",
        label: "Compression",
        help: "Evens out loud and quiet lines",
        min: 0.0,
        max: 100.0,
        step: 5.0,
        unit: "%",
        off: 0.0,
    },
    Control {
        group: "Voice dynamics and place",
        label: "Pan",
        help: "Left or right of center",
        min: -100.0,
        max: 100.0,
        step: 5.0,
        unit: "",
        off: 0.0,
    },
    Control {
        group: "Voice dynamics and place",
        label: "Doubling",
        help: "A second, slightly late voice, for a fuller sound",
        min: 0.0,
        max: 100.0,
        step: 5.0,
        unit: "%",
        off: 0.0,
    },
    Control {
        group: "Voice echo and reverb",
        label: "Echo",
        help: "How loud the echo is",
        min: 0.0,
        max: 100.0,
        step: 5.0,
        unit: "%",
        off: 0.0,
    },
    Control {
        group: "Voice echo and reverb",
        label: "Echo time",
        help: "How long before it comes back",
        min: 60.0,
        max: 900.0,
        step: 20.0,
        unit: "ms",
        off: 320.0,
    },
    Control {
        group: "Voice echo and reverb",
        label: "Echo repeats",
        help: "How much each echo echoes again",
        min: 0.0,
        max: 80.0,
        step: 5.0,
        unit: "%",
        off: 30.0,
    },
    Control {
        group: "Voice echo and reverb",
        label: "Reverb",
        help: "The sound of a room",
        min: 0.0,
        max: 100.0,
        step: 5.0,
        unit: "%",
        off: 0.0,
    },
    Control {
        group: "Voice echo and reverb",
        label: "Room size",
        help: "From a small room to a hall",
        min: 0.3,
        max: 5.0,
        step: 0.1,
        unit: "s",
        off: 1.6,
    },
    Control {
        group: "Background music",
        label: "Bass",
        help: "The low end of the music",
        min: -12.0,
        max: 12.0,
        step: 1.0,
        unit: "dB",
        off: 0.0,
    },
    Control {
        group: "Background music",
        label: "Treble",
        help: "The top of the music",
        min: -12.0,
        max: 12.0,
        step: 1.0,
        unit: "dB",
        off: 0.0,
    },
    Control {
        group: "Background music",
        label: "Room for the voice",
        help: "Dips the music where voices sit, so the voice comes through",
        min: 0.0,
        max: 12.0,
        step: 1.0,
        unit: "dB",
        off: 0.0,
    },
];

/// As recorded, and a start for each kind of voice.
pub const PRESETS: [(&str, Values); 10] = [
    ("As recorded", [20.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 320.0, 30.0, 0.0, 1.6, 0.0, 0.0, 0.0]),
    ("Female vocal, high", [180.0, -2.0, 2.0, 4.0, 35.0, 0.0, 10.0, 0.0, 320.0, 30.0, 16.0, 1.4, 0.0, 0.0, 3.0]),
    ("Female vocal, medium", [150.0, -1.0, 3.0, 3.0, 40.0, 0.0, 10.0, 0.0, 320.0, 30.0, 14.0, 1.3, 0.0, 0.0, 3.0]),
    ("Female vocal, low", [120.0, 1.0, 4.0, 2.0, 45.0, 0.0, 8.0, 0.0, 320.0, 30.0, 12.0, 1.2, 0.0, 0.0, 3.0]),
    ("Mid-range vocal, high", [120.0, 0.0, 4.0, 3.0, 45.0, 0.0, 8.0, 0.0, 320.0, 30.0, 14.0, 1.3, 0.0, 0.0, 4.0]),
    ("Mid-range vocal, medium", [100.0, 1.0, 4.0, 2.0, 50.0, 0.0, 6.0, 0.0, 320.0, 30.0, 12.0, 1.2, 0.0, 0.0, 4.0]),
    ("Mid-range vocal, low", [90.0, 2.0, 5.0, 1.0, 50.0, 0.0, 6.0, 0.0, 320.0, 30.0, 10.0, 1.1, 0.0, 0.0, 4.0]),
    ("Low vocal, high", [90.0, 1.0, 5.0, 2.0, 50.0, 0.0, 4.0, 0.0, 320.0, 30.0, 10.0, 1.2, 0.0, 0.0, 5.0]),
    ("Low vocal, medium", [70.0, 2.0, 6.0, 1.0, 55.0, 0.0, 4.0, 0.0, 320.0, 30.0, 8.0, 1.1, 0.0, 0.0, 5.0]),
    ("Low vocal, low", [50.0, 3.0, 6.0, 0.0, 60.0, 0.0, 0.0, 0.0, 320.0, 30.0, 8.0, 1.0, 0.0, 0.0, 6.0]),
];

pub fn off() -> Values {
    PRESETS[0].1
}

pub fn preset_name(values: &Values) -> &'static str {
    PRESETS.iter().find(|(_, preset)| preset == values).map_or("Your own settings", |(name, _)| name)
}

/// Whatever was kept, held to what the controls can do.
pub fn sane(kept: &[f32]) -> Values {
    let mut values = off();
    for ((value, kept), control) in values.iter_mut().zip(kept).zip(&CONTROLS) {
        if kept.is_finite() {
            *value = kept.clamp(control.min, control.max);
        }
    }
    values
}

/// Moves one control by a number of its steps.
pub fn step(values: &mut Values, at: usize, by: i32) {
    if let (Some(value), Some(control)) = (values.get_mut(at), CONTROLS.get(at)) {
        let to = ((*value + by as f32 * control.step) / control.step).round() * control.step;
        *value = to.clamp(control.min, control.max);
    }
}

pub fn words(at: usize, value: f32) -> String {
    let Some(control) = CONTROLS.get(at) else { return String::new() };
    let whole = value.round();
    match control.unit {
        "" if value == 0.0 => "Center".to_owned(),
        "" => format!("{}% {}", whole.abs(), if value < 0.0 { "left" } else { "right" }),
        "Hz" if value <= control.off => "Off".to_owned(),
        "dB" => format!("{}{whole} dB", if value > 0.0 { "+" } else { "" }),
        "s" => format!("{value:.1} s"),
        "%" => format!("{whole}%"),
        unit => format!("{whole} {unit}"),
    }
}

/// The same, as the sound engine takes it.
pub fn wanted(values: &Values) -> Voice {
    let [
        low_cut,
        bass,
        presence,
        air,
        compress,
        pan,
        double,
        echo,
        echo_time,
        echo_repeats,
        reverb,
        room,
        music_bass,
        music_treble,
        pocket,
    ] = *values;
    Voice {
        low_cut,
        bass,
        presence,
        air,
        compress: compress / 100.0,
        pan: pan / 100.0,
        double: double / 100.0,
        echo: echo / 100.0,
        echo_time: echo_time / 1000.0,
        echo_repeats: echo_repeats / 100.0,
        reverb: reverb / 100.0,
        room,
        music_bass,
        music_treble,
        pocket,
    }
}
