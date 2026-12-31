//! The bibliography that rule citations point into.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Source {
    pub id: &'static str,
    /// The authors as a short reference in running text names them, such as "Kostka, Payne and Almén".
    pub short: &'static str,
    pub reference: &'static str,
}

pub const TEMPERLEY_2001: &str = "temperley2001";
pub const TEMPERLEY_2007: &str = "temperley2007";
pub const KOSTKA_PAYNE_ALMEN_2023: &str = "kostka2023";
pub const SCHULTZ_ET_AL_2018: &str = "schultz2018";
pub const BURSTEIN_STRAUS_2016: &str = "burstein2016";
pub const LERDAHL_JACKENDOFF_1983: &str = "lerdahl1983";
pub const CAPLIN_1998: &str = "caplin1998";
pub const CAPLIN_2024: &str = "caplin2024";
pub const ALDWELL_SCHACHTER_CADWALLADER_2019: &str = "aldwell2019";
pub const KRUMHANSL_1990: &str = "krumhansl1990";
pub const LERDAHL_2001: &str = "lerdahl2001";

pub const SOURCES: &[Source] = &[
    Source {
        id: TEMPERLEY_2001,
        short: "Temperley",
        reference: "Temperley, David. 2001. The Cognition of Basic Musical Structures. Cambridge, MA: MIT Press.",
    },
    Source {
        id: TEMPERLEY_2007,
        short: "Temperley",
        reference: "Temperley, David. 2007. Music and Probability. Cambridge, MA: MIT Press.",
    },
    Source {
        id: KOSTKA_PAYNE_ALMEN_2023,
        short: "Kostka, Payne and Almén",
        reference: "Kostka, Stefan, Dorothy Payne, and Byron Almén. 2023. Tonal Harmony, with an Introduction to Post-Tonal Music. 9th ed. New York: McGraw-Hill.",
    },
    Source {
        id: SCHULTZ_ET_AL_2018,
        short: "Condit-Schultz, Ju and Fujinaga",
        reference: "Condit-Schultz, Nathaniel, Yaolong Ju, and Ichiro Fujinaga. 2018. \"A Flexible Approach to Automated Harmonic Analysis: Multiple Annotations of Chorales by Bach and Prætorius.\" In Proceedings of the 19th International Society for Music Information Retrieval Conference, 66–73. Paris.",
    },
    Source {
        id: BURSTEIN_STRAUS_2016,
        short: "Burstein and Straus",
        reference: "Burstein, L. Poundie, and Joseph N. Straus. 2016. Concise Introduction to Tonal Harmony. New York: W. W. Norton.",
    },
    Source {
        id: LERDAHL_JACKENDOFF_1983,
        short: "Lerdahl and Jackendoff",
        reference: "Lerdahl, Fred, and Ray Jackendoff. 1983. A Generative Theory of Tonal Music. Cambridge, MA: MIT Press.",
    },
    Source {
        id: CAPLIN_1998,
        short: "Caplin (1998)",
        reference: "Caplin, William E. 1998. Classical Form: A Theory of Formal Functions for the Instrumental Music of Haydn, Mozart, and Beethoven. New York: Oxford University Press.",
    },
    Source {
        id: CAPLIN_2024,
        short: "Caplin",
        reference: "Caplin, William E. 2024. Cadence: A Study of Closure in Tonal Music. New York: Oxford University Press.",
    },
    Source {
        id: ALDWELL_SCHACHTER_CADWALLADER_2019,
        short: "Aldwell, Schachter and Cadwallader",
        reference: "Aldwell, Edward, Carl Schachter, and Allen Cadwallader. 2019. Harmony and Voice Leading. 5th ed. Boston: Cengage.",
    },
    Source {
        id: KRUMHANSL_1990,
        short: "Krumhansl",
        reference: "Krumhansl, Carol L. 1990. Cognitive Foundations of Musical Pitch. New York: Oxford University Press.",
    },
    Source {
        id: LERDAHL_2001,
        short: "Lerdahl",
        reference: "Lerdahl, Fred. 2001. Tonal Pitch Space. New York: Oxford University Press.",
    },
];
