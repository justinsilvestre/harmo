//! The evidence for a reading in the music heard by the report point (`notes`).
//!
//! A chord has evidence where its root, third and any seventh sound, its bass sounds lowest, and it fits the notes
//! nearly as well as any chord on a note sounding there: a chord is identified by the notes that sound, and without
//! its root a chord "might be heard" as another (Kostka, Payne and Almén 2023, p. 121); its inversion is "determined
//! only by what member of the chord is in the bass" (p. 43); and a note outside the chord at the moment, such as a
//! suspension or appoggiatura, is heard as decoration once it resolves (pp. 185–216).

pub mod notes;
